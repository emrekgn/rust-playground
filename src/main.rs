use std::net::TcpListener;
use std::{
    io::{Error, Read, Write},
    net::TcpStream,
};

fn main() {
    // You can use print statements as follows for debugging, they'll be visible when running tests.
    println!("Logs from your program will appear here!");

    let listener = TcpListener::bind("127.0.0.1:4221").unwrap();

    for stream in listener.incoming() {
        match stream {
            Ok(mut _stream) => {
                println!("accepted new connection");

                let request_target = get_request_target(&mut _stream).unwrap();
                println!("request_target: {request_target}");

                let _result;
                let parts: Vec<&str> = request_target.split('/').collect();
                println!("parts: {:?}", parts);

                if request_target == "/" {
                    _result = _stream.write(b"HTTP/1.1 200 OK\r\n\r\n");
                } else if parts[1] == "echo" {
                    let content_len = parts[2].len();
                    let response = format!(
                        "HTTP/1.1 200 OK\r\n\
                        Content-Type: text/plain\r\n\
                        Content-Length: {}\r\n\r\n\
                        {}",
                        content_len, parts[2]
                    );
                    _result = _stream.write(response.as_bytes());
                } else {
                    _result = _stream.write(b"HTTP/1.1 404 Not Found\r\n\r\n");
                }
                if _result.is_err() {
                    println!("failed to write to result");
                }
            }
            Err(e) => {
                println!("error: {}", e);
            }
        }
    }
}

fn get_request_target(stream: &mut TcpStream) -> Result<String, Error> {
    let mut buffer: [u8; 512] = [0; 512];
    let bytes_read = stream.read(&mut buffer);

    let request_str = String::from_utf8_lossy(&buffer[..bytes_read?]);

    if let Some(first_line) = request_str.lines().next() {
        let parts: Vec<&str> = first_line.split_whitespace().collect();

        if parts.len() >= 2 {
            return Ok(parts[1].to_string());
        }
    }

    return Err(std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        "Invalid HTTP request format",
    ));
}
