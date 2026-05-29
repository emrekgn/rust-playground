use flate2::Compression;
use flate2::write::GzEncoder;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::fs::File;
use std::io::BufRead;
use std::io::BufReader;
use std::io::ErrorKind;
use std::net::TcpListener;
use std::path::Path;
use std::str::FromStr;
use std::thread;
use std::{
    io::{Error, Read, Write},
    net::TcpStream,
};

#[derive(Debug, PartialEq)]
enum HttpVerb {
    POST,
    GET,
}

impl FromStr for HttpVerb {
    type Err = ();

    fn from_str(input: &str) -> Result<HttpVerb, Self::Err> {
        match input.to_lowercase().as_str() {
            "get" => Ok(HttpVerb::GET),
            "post" => Ok(HttpVerb::POST),
            _ => Err(()),
        }
    }
}

struct HttpRequest {
    verb: HttpVerb,
    request_target: String,
    headers: HashMap<String, String>,
    body: String,
}

const USER_AGENT_HEADER: &str = "User-Agent";
const ACCEPT_ENCODING: &str = "Accept-Encoding";
const CONNECTION: &str = "Connection";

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

    loop {
        let req = match parse_request(&mut stream) {
            Ok(req) => req,
            Err(_) => break, // Client closed connection or bad request
        };

        let keep_alive = req
            .headers
            .get("Connection")
            .map(|v| v.to_lowercase() != "close")
            .unwrap_or(true); // HTTP/1.1 default is keep-alive

        let result = match req.request_target.as_str() {
            "/" => handle_root(&mut stream),
            "/user-agent" => handle_user_agent(&mut stream, &req),
            path if path.starts_with("/files/") => {
                let filename = &path[7..]; // Extract file name
                if req.verb == HttpVerb::GET {
                    handle_get_file(&mut stream, filename)
                } else if req.verb == HttpVerb::POST {
                    handle_post_file(&mut stream, filename, req.body.as_str())
                } else {
                    handle_404(&mut stream)
                }
            }
            path if path.starts_with("/echo/") => {
                let echo = &path[6..]; // Extract string to echo
                handle_echo(&mut stream, echo, &req)
            }
            _ => handle_404(&mut stream),
        };

        if result.is_err() || !keep_alive {
            break;
        }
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

fn handle_echo(stream: &mut TcpStream, echo: &str, req: &HttpRequest) -> Result<usize, Error> {
    let content_len = echo.len();
    let response: String;
    if req.headers.contains_key(ACCEPT_ENCODING)
        && req
            .headers
            .get(ACCEPT_ENCODING)
            .unwrap_or(&"".to_string())
            .contains("gzip")
    {
        // Compress the body first, into a buffer
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(echo.as_bytes())?;
        let compressed = encoder.finish()?;

        let header = format!(
            "HTTP/1.1 200 OK\r\n\
            Content-Type: text/plain\r\n\
            Content-Encoding: gzip\r\n\
            Content-Length: {}\r\n\r\n",
            compressed.len()
        );

        let mut response = header.into_bytes();
        response.extend_from_slice(&compressed);
        stream.write(&response)
    } else {
        if req
            .headers
            .get(CONNECTION)
            .unwrap_or(&"".to_string())
            .to_lowercase()
            == "close"
        {
            response = format!(
                "HTTP/1.1 200 OK\r\n\
                Content-Type: text/plain\r\n\
                Connection: close\r\n\
                Content-Length: {}\r\n\r\n\
            {}",
                content_len, echo
            );
            stream.write(response.as_bytes())
        } else {
            response = format!(
                "HTTP/1.1 200 OK\r\n\
                Content-Type: text/plain\r\n\
                Content-Length: {}\r\n\r\n\
            {}",
                content_len, echo
            );
            stream.write(response.as_bytes())
        }
    }
}

fn handle_get_file(stream: &mut TcpStream, filename: &str) -> Result<usize, Error> {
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

fn handle_post_file(stream: &mut TcpStream, filename: &str, body: &str) -> Result<usize, Error> {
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
    let mut file = File::create(path)?;
    println!("body built: {body}");
    let _ = write!(file, "{}", body);

    stream.write(b"HTTP/1.1 201 Created\r\n\r\n")
}

fn handle_404(stream: &mut TcpStream) -> Result<usize, Error> {
    stream.write(b"HTTP/1.1 404 Not Found\r\n\r\n")
}

fn parse_request(stream: &mut TcpStream) -> Result<HttpRequest, Error> {
    let mut reader = BufReader::new(stream.try_clone()?); // try_clone so we don't consume stream
    let mut req: HttpRequest = HttpRequest {
        verb: HttpVerb::GET,
        request_target: String::new(),
        headers: HashMap::new(),
        body: String::new(),
    };

    // 1. Request line
    let mut first_line = String::new();
    reader.read_line(&mut first_line)?;
    if first_line.is_empty() {
        return Err(Error::new(ErrorKind::UnexpectedEof, "Connection closed"));
    }
    let parts: Vec<&str> = first_line.split_whitespace().collect();
    if parts.len() >= 2 {
        req.verb = HttpVerb::from_str(parts[0]).unwrap();
        req.request_target = parts[1].to_string();
    }

    // 2. Headers - break on the empty line that separates headers from body
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?; // blocks until a \n arrives rather than doing one big read() and hoping everything is there
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((key, value)) = trimmed.split_once(':') {
            req.headers
                .insert(key.to_string(), value.trim().to_string());
        }
    }

    // 3. Body - read exactly Content-Length bytes
    if let Some(len_str) = req.headers.get("Content-Length") {
        if let Ok(content_length) = len_str.parse::<usize>() {
            let mut body = vec![0u8; content_length];
            reader.read_exact(&mut body)?;
            req.body = String::from_utf8_lossy(&body).to_string();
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
