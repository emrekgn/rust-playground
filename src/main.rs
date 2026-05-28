use std::collections::HashMap;
use std::env;
use std::fs;
use std::net::TcpListener;
use std::path::Path;
use std::thread;
use std::{
    io::{Error, Read, Write},
    net::TcpStream,
};

struct HttpRequest {
    request_target: String,
    headers: HashMap<String, String>,
}

const USER_AGENT_HEADER: &str = "User-Agent";

fn main() {
    let listener = TcpListener::bind("127.0.0.1:4221").unwrap();

    for stream in listener.incoming() {
        match stream {
            Ok(mut _stream) => {
                thread::spawn(|| {
                    handle_stream(_stream);
                });
            }
            Err(e) => {
                println!("error: {}", e);
            }
        }
    }
}

fn handle_stream(mut stream: TcpStream) {
    println!("accepted new connection");
    let req = parse_request(&mut stream, USER_AGENT_HEADER).unwrap();
    let _result;

    _result = match req.request_target.as_str() {
        "/" => handle_root(&mut stream),
        "/user-agent" => handle_user_agent(&mut stream, &req),
        path if path.starts_with("/files/") => {
            let filename = &path[7..]; // Extract file name
            handle_files(&mut stream, filename)
        }
        path if path.starts_with("/echo/") => {
            let echo = &path[6..]; // Extract string to echo
            handle_echo(&mut stream, echo)
        }
        _ => handle_404(&mut stream),
    };
    if _result.is_err() {
        println!("failed to write to result");
    }
}

fn handle_root(stream: &mut TcpStream) -> Result<usize, Error> {
    stream.write(b"HTTP/1.1 200 OK\r\n\r\n")
}

fn handle_user_agent(stream: &mut TcpStream, req: &HttpRequest) -> Result<usize, Error> {
    let user_agent = req.headers.get(&USER_AGENT_HEADER.to_string()).unwrap();
    let content_len = user_agent.len();
    let response = format!(
        "HTTP/1.1 200 OK\r\n\
                        Content-Type: text/plain\r\n\
                        Content-Length: {}\r\n\r\n\
                        {}",
        content_len, user_agent
    );
    stream.write(response.as_bytes())
}

fn handle_echo(stream: &mut TcpStream, echo: &str) -> Result<usize, Error> {
    let content_len = echo.len();
    let response = format!(
        "HTTP/1.1 200 OK\r\n\
        Content-Type: text/plain\r\n\
        Content-Length: {}\r\n\r\n\
        {}",
        content_len, echo
    );
    stream.write(response.as_bytes())
}

fn handle_files(stream: &mut TcpStream, filename: &str) -> Result<usize, Error> {
    // Get file directory
    let args: Vec<String> = env::args().collect();
    let directory: &String;
    if args.len() >= 3 && args[1] == "--directory" {
        directory = &args[2];
        println!("The directory is: {}", directory);
    } else {
        return stream.write(b"HTTP/1.1 404 Not Found\r\n\r\n");
    }

    let path = Path::new(directory).join(filename);
    if !path.exists() {
        stream.write(b"HTTP/1.1 404 Not Found\r\n\r\n")
    } else {
        let contents: String = fs::read_to_string(path)?;
        let content_len = contents.len();
        let response = format!(
            "HTTP/1.1 200 OK\r\n\
            Content-Type: application/octet-stream\r\n\
            Content-Length: {}\r\n\r\n\
            {}",
            content_len, contents
        );
        stream.write(response.as_bytes())
    }
}

fn handle_404(stream: &mut TcpStream) -> Result<usize, Error> {
    stream.write(b"HTTP/1.1 404 Not Found\r\n\r\n")
}

fn parse_request(stream: &mut TcpStream, header: &str) -> Result<HttpRequest, Error> {
    let mut buffer: [u8; 512] = [0; 512];
    let mut req: HttpRequest = HttpRequest {
        request_target: String::new(),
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
        }
    }

    if let Some(header_line) = it.find(|&x| x.starts_with(header)) {
        if let Some((_, value)) = header_line.split_once(':') {
            let clean_value = value.trim(); // This removes the space after the colon
            req.headers
                .insert(header.to_string(), clean_value.to_string());
        }
    }

    if req.request_target.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Invalid HTTP request format",
        ));
    }

    Ok(req)
}
