//! The handoff of a later launch: the request line, the token check, the lock, and a stale
//! address file.

use std::io::Cursor;
use std::net::{Ipv4Addr, TcpListener};
use std::sync::mpsc;
use std::time::Duration;

use pob_fixtures::DesktopFixture;

use super::handoff::{HandoffRequest, InstanceAddress, read_answer, read_request, write_request};
use super::{ADDRESS_FILE, Claim, HandoffError, claim, hand_off, write_address};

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
    instance.serve(move |links| {
        let _ = sender.send(links);
    });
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
