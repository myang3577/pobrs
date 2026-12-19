use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread;
use std::time::{Duration, Instant};

use super::https_get;

#[test]
fn returns_redirect_to_the_download_loop() -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let base = format!("http://{}", listener.local_addr()?);
    let location = format!("{base}/next");
    let response = format!(
        "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    let server = thread::spawn(move || -> std::io::Result<()> {
        let (mut stream, _) = listener.accept()?;
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        let mut lines = BufReader::new(&stream).lines();
        while let Some(line) = lines.next().transpose()? {
            if line.is_empty() {
                break;
            }
        }
        stream.write_all(response.as_bytes())
    });

    let answer = https_get(&base, Instant::now() + Duration::from_secs(2))?;
    server.join().map_err(|_| "HTTP server thread panicked")??;
    assert_eq!(answer.status, 302);
    assert_eq!(answer.location.as_deref(), Some(location.as_str()));
    Ok(())
}
