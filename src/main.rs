use std::collections::HashMap;
use std::net::TcpListener;
use std::{
    io::{Error, Read, Write},
    net::TcpStream,
};

struct HttpRequest {
    request_target: String,
    request_target_parts: Vec<String>,
    headers: HashMap<String, String>,
}

fn main() {
    // You can use print statements as follows for debugging, they'll be visible when running tests.
    println!("Logs from your program will appear here!");

    let listener = TcpListener::bind("127.0.0.1:4221").unwrap();
    const USER_AGENT_HEADER: &str = "User-Agent";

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
                } else if request_target == "/user-agent" {
                    let user_agent: String =
                        get_request_header(&mut _stream, USER_AGENT_HEADER).unwrap();
                    let content_len = user_agent.len();
                    let response = format!(
                        "HTTP/1.1 200 OK\r\n\
                        Content-Type: text/plain\r\n\
                        Content-Length: {}\r\n\r\n\
                        {}",
                        content_len, user_agent
                    );
                    _result = _stream.write(response.as_bytes());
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

fn parse_request(stream: &mut TcpStream, header: &str) -> Result<HttpRequest, Error> {
    let mut buffer: [u8; 512] = [0; 512];
    let mut req: HttpRequest = HttpRequest {
        request_target: String::new(),
        request_target_parts: vec![],
        headers: HashMap::new(),
    };

    let bytes_read = stream.read(&mut buffer);
    let request_str = String::from_utf8_lossy(&buffer[..bytes_read?]);
    let mut it = request_str.lines();

    // Fill request target & its parts (parts are set only for convenience)
    if let Some(first_line) = it.next() {
        let parts: Vec<&str> = first_line.split_whitespace().collect();

        if parts.len() >= 2 {
            req.request_target = parts[1].to_string();
            let parts: Vec<&str> = parts[1].split('/').collect();
            req.request_target_parts = parts.iter().map(|&s| s.to_owned()).collect();
        }
    }

    if let Some(header_line) = it.find(|&x| x.starts_with(header)) {
        let header_val = header_line.replace(header, "");
        if !header_val.is_empty() {
            req.headers
                .insert(header.to_string(), header_val.trim().to_string());
        }
    }

    return Err(std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        "Invalid HTTP request format",
    ));
}
