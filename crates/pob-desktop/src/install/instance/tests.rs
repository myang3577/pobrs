//! The handoff of a later launch: the request line, the token check, the lock, a stale or late
//! address file, and peers that do not finish their request.

use std::io::Cursor;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use pob_fixtures::DesktopFixture;

use super::handoff::{HandoffRequest, InstanceAddress, read_answer, read_request, write_request};
use super::{ADDRESS_FILE, Claim, HandoffError, Instance, claim, hand_off, write_address};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn request_line(token: &str, links: &[&str]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut line = Vec::new();
    let request = HandoffRequest {
        token: token.to_owned(),
        links: links.iter().map(|link| (*link).to_owned()).collect(),
    };
    write_request(&mut line, &request)?;
    Ok(line)
}

#[test]
fn a_request_with_the_token_gives_its_links() -> TestResult {
    let line = request_line("secret", &["pob:pobbin/abc", "pob2:poe2db/def"])?;
    assert_eq!(line.last(), Some(&b'\n'), "one line");
    let links = read_request(Cursor::new(line), "secret")?;
    assert_eq!(links, ["pob:pobbin/abc", "pob2:poe2db/def"]);

    let empty = read_request(Cursor::new(request_line("secret", &[])?), "secret")?;
    assert!(empty.is_empty(), "no links asks for a new window");
    Ok(())
}

#[test]
fn a_request_with_another_token_or_no_json_is_refused() -> TestResult {
    let line = request_line("guess", &["pob:pobbin/abc"])?;
    assert_eq!(
        read_request(Cursor::new(line), "secret"),
        Err(HandoffError::WrongToken)
    );
    let http = Cursor::new(b"POST / HTTP/1.1\r\n".to_vec());
    assert!(matches!(
        read_request(http, "secret"),
        Err(HandoffError::InvalidRequest(_))
    ));
    Ok(())
}

#[test]
fn only_the_ok_answer_accepts() {
    assert_eq!(read_answer(Cursor::new(b"ok\n".to_vec())), Ok(()));
    assert_eq!(
        read_answer(Cursor::new(b"wrong token\n".to_vec())),
        Err(HandoffError::Refused("wrong token".to_owned()))
    );
    assert_eq!(
        read_answer(Cursor::new(Vec::new())),
        Err(HandoffError::Refused(String::new())),
        "a closed connection refuses"
    );
}

#[test]
fn a_later_launch_hands_its_links_to_the_first_process() -> TestResult {
    let fixture = DesktopFixture::new("instance_handoff")?;
    let dir = fixture.root().join("app");
    let Claim::First(instance) = claim(&dir)? else {
        return Err("the first claim takes the lock".into());
    };
    assert!(
        matches!(claim(&dir)?, Claim::Running),
        "a second claim finds the running process"
    );

    let (sender, received) = mpsc::channel();
    instance.serve(move |links| sender.send(links).is_ok());
    hand_off(&dir, vec!["pob:pobbin/abc".to_owned()])?;
    hand_off(&dir, Vec::new())?;
    let timeout = Duration::from_secs(5);
    assert_eq!(received.recv_timeout(timeout)?, ["pob:pobbin/abc"]);
    assert_eq!(received.recv_timeout(timeout)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_stale_address_file_is_an_error() -> TestResult {
    let fixture = DesktopFixture::new("instance_stale")?;
    let dir = fixture.root().join("app");
    assert!(matches!(
        hand_off(&dir, Vec::new()),
        Err(HandoffError::Address { .. })
    ));

    // A port that nothing listens on any more.
    let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
        .local_addr()?
        .port();
    std::fs::create_dir_all(&dir)?;
    write_address(
        &dir,
        &InstanceAddress {
            port,
            token: "secret".to_owned(),
        },
    )?;
    assert!(dir.join(ADDRESS_FILE).is_file());
    assert!(matches!(
        hand_off(&dir, Vec::new()),
        Err(HandoffError::Unreachable { port: stale, .. }) if stale == port
    ));
    Ok(())
}

/// A first process in a new app data directory, which sends the links of each launch to
/// `received`.
struct Serving {
    _fixture: DesktopFixture,
    dir: PathBuf,
    received: mpsc::Receiver<Vec<String>>,
}

fn serving(label: &str) -> Result<Serving, Box<dyn std::error::Error>> {
    let fixture = DesktopFixture::new(label)?;
    let dir = fixture.root().join("app");
    let (sender, received) = mpsc::channel();
    first_instance(&dir)?.serve(move |links| sender.send(links).is_ok());
    Ok(Serving {
        _fixture: fixture,
        dir,
        received,
    })
}

fn first_instance(dir: &Path) -> Result<Instance, Box<dyn std::error::Error>> {
    match claim(dir)? {
        Claim::First(instance) => Ok(instance),
        Claim::Running => Err("the first claim takes the lock".into()),
    }
}

/// Connects to the first process in `dir` and sends nothing.
fn stalled_peer(dir: &Path) -> Result<TcpStream, Box<dyn std::error::Error>> {
    let text = std::fs::read_to_string(dir.join(ADDRESS_FILE))?;
    let address: InstanceAddress = serde_json::from_str(&text)?;
    Ok(TcpStream::connect((Ipv4Addr::LOCALHOST, address.port))?)
}

#[test]
fn a_peer_that_does_not_finish_its_request_does_not_block_a_launch() -> TestResult {
    let Serving {
        _fixture,
        dir,
        received,
    } = serving("instance_stalled_peer")?;

    let _stalled = stalled_peer(&dir)?;
    let start = Instant::now();
    hand_off(&dir, vec!["pob:pobbin/abc".to_owned()])?;
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "no wait for the peer"
    );
    assert_eq!(
        received.recv_timeout(Duration::from_secs(5))?,
        ["pob:pobbin/abc"]
    );
    Ok(())
}

#[test]
fn the_first_process_reads_a_few_requests_at_a_time() -> TestResult {
    let Serving {
        _fixture,
        dir,
        received,
    } = serving("instance_busy")?;

    let stalled = (0..4)
        .map(|_| stalled_peer(&dir))
        .collect::<Result<Vec<_>, _>>()?;
    assert!(
        hand_off(&dir, vec!["pob:pobbin/abc".to_owned()]).is_err(),
        "every reader waits for a peer"
    );
    assert!(received.try_recv().is_err());

    // The deadline of the request frees the readers.
    thread::sleep(Duration::from_millis(2500));
    hand_off(&dir, Vec::new())?;
    assert_eq!(
        received.recv_timeout(Duration::from_secs(5))?,
        Vec::<String>::new()
    );
    drop(stalled);
    Ok(())
}

#[test]
fn a_launch_after_the_quit_started_is_refused() -> TestResult {
    let fixture = DesktopFixture::new("instance_quitting")?;
    let dir = fixture.root().join("app");
    first_instance(&dir)?.serve(|_| false);
    assert_eq!(
        hand_off(&dir, Vec::new()),
        Err(HandoffError::Refused(HandoffError::Quitting.to_string()))
    );
    Ok(())
}

#[test]
fn a_launch_waits_for_a_first_process_that_starts() -> TestResult {
    let fixture = DesktopFixture::new("instance_starting")?;
    let dir = fixture.root().join("app");
    let (sender, received) = mpsc::channel();
    let starting = dir.clone();
    let first = thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        first_instance(&starting)
            .map(|instance| instance.serve(move |links| sender.send(links).is_ok()))
            .map_err(|error| error.to_string())
    });
    hand_off(&dir, vec!["pob:pobbin/abc".to_owned()])?;
    assert_eq!(
        first.join().map_err(|_| "the first process starts")?,
        Ok(())
    );
    assert_eq!(
        received.recv_timeout(Duration::from_secs(5))?,
        ["pob:pobbin/abc"]
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn only_the_owner_can_read_the_address_file() -> TestResult {
    use std::os::unix::fs::PermissionsExt;

    let fixture = DesktopFixture::new("instance_file_mode")?;
    let dir = fixture.root().join("app");
    let _instance = first_instance(&dir)?;
    let mode = std::fs::metadata(dir.join(ADDRESS_FILE))?
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    Ok(())
}
