
    #[test]
    fn test_attach_filename_searches_recursively_and_includes_content() {
        let root = create_test_dir();
        let src_dir = root.join("src");
        std::fs::create_dir_all(&src_dir).expect("src dir should be created");
        let attachment = src_dir.join("app.rs");
        fs::write(&attachment, TEST_ATTACHMENT_TEXT).expect("attachment should exist");
        let (endpoint, rx, handle) = start_test_server();
        let mut sidebar = CoderSidebar::new(&root, None, endpoint.clone(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        
        let effects = sidebar.attach_file("app.rs");
        assert!(effects.iter().any(|effect| matches!(effect, SidebarCommand::SetStatus(message) if message.contains("app.rs"))));

        
        let effects = sidebar.send_text_request("hi");
        assert!(effects.iter().any(|effect| matches!(effect, SidebarCommand::ClearError)));
        let request_body = rx.recv().expect("request body should be received");
        handle.join().expect("server should join");
        assert!(request_body.contains("hi"));
        assert!(request_body.contains(TEST_ATTACHMENT_TEXT), "Attachment content should be included");
    }

        #[test]
        fn test_attach_command_adds_attachment_and_includes_content() {
            let root = create_test_dir();
            let attachment = root.join(TEST_FILE_NAME);
            fs::write(&attachment, TEST_ATTACHMENT_TEXT).expect("attachment should exist");
            let (endpoint, rx, handle) = start_test_server();
            let mut sidebar = CoderSidebar::new(&root, None, endpoint.clone(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

            
            let effects = sidebar.attach_file(TEST_FILE_NAME);
            assert!(effects.iter().any(|effect| matches!(effect, SidebarCommand::SetStatus(message) if message.contains(TEST_FILE_NAME))));

            
            let effects = sidebar.send_text_request(TEST_REQUEST_TEXT);
            assert!(effects.iter().any(|effect| matches!(effect, SidebarCommand::ClearError)));
            let request_body = rx.recv().expect("request body should be received");
            handle.join().expect("server should join");
            assert!(request_body.contains(TEST_REQUEST_TEXT));
            assert!(request_body.contains(TEST_ATTACHMENT_TEXT));
        }

        #[test]
        fn test_attach_in_text_does_not_attach() {
            let root = create_test_dir();
            let attachment = root.join(TEST_FILE_NAME);
            fs::write(&attachment, TEST_ATTACHMENT_TEXT).expect("attachment should exist");
            let (endpoint, rx, handle) = start_test_server();
            let mut sidebar = CoderSidebar::new(&root, None, endpoint.clone(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

            
            let prompt = format!("test /attach {}", TEST_FILE_NAME);
            let effects = sidebar.send_text_request(&prompt);
            assert!(effects.iter().any(|effect| matches!(effect, SidebarCommand::ClearError)));
            let request_body = rx.recv().expect("request body should be received");
            handle.join().expect("server should join");
            assert!(request_body.contains(&prompt));
            assert!(!request_body.contains(TEST_ATTACHMENT_TEXT), "Attachment content should NOT be included");
        }
    use super::*;
    use std::{
        net::{TcpListener, TcpStream},
        io::{Read, Write},
        sync::mpsc,
        thread,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };

    const CODER_RESPONSE_SEPARATOR: &str = "\r\n\r\n";
    const TEST_DIR_PREFIX: &str = "aicoder-sidebar-test";
    const TEST_FILE_NAME: &str = "note.txt";
    const TEST_REQUEST_TEXT: &str = "summarize this";
    const TEST_ATTACHMENT_TEXT: &str = "hello from attachment";
    const TEST_FETCH_BODY: &str = "fetch body";
    const TEST_RUN_COMMAND: &str = "printf 'ok'";
    const TEST_REPO_INSTRUCTION_FILE: &str = ".github/copilot-instructions.md";
    const TEST_PATH_INSTRUCTION_FILE: &str = ".github/instructions/rust.instructions.md";
    const TEST_PATH_INSTRUCTION_BODY: &str = "Prefer explicit Rust error handling.";
    const TEST_REPO_INSTRUCTION_BODY: &str = "Always follow repository validation instructions.";
    const TEST_EXCLUDED_PATH_INSTRUCTION_BODY: &str = "This excluded instruction should never be sent.";
    const TEST_RS_ATTACHMENT_PATH: &str = "src/main.rs";
    const TEST_PATH_INSTRUCTION_FRONTMATTER: &str = "---\napplyTo: \"src/**/*.rs\"\n---\n";
    const TEST_EXCLUDED_PATH_INSTRUCTION_FRONTMATTER: &str = "---\napplyTo: \"src/**/*.rs\"\nexcludeAgent: \"coding-agent\"\n---\n";

    fn create_test_dir() -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be valid")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("{TEST_DIR_PREFIX}-{unique}"));
        fs::create_dir_all(&dir).expect("test dir should be created");
        dir
    }

    fn write_workspace_file(root: &Path, relative_path: &str, content: &str) {
        let path = root.join(relative_path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent dir should be created");
        }
        fs::write(path, content).expect("workspace file should be written");
    }

    fn start_test_server() -> (CoderEndpoint, mpsc::Receiver<String>, thread::JoinHandle<()>) {
        let listener = TcpListener::bind((CODER_ENDPOINT_HOST, 0)).expect("listener should bind");
        let port = listener.local_addr().expect("local addr should exist").port();
        let (tx, rx) = mpsc::channel();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("connection should arrive");
            let body = read_http_request_body(&mut stream);
            tx.send(body.clone()).expect("request body should be captured");
            let response_body = format!("timestamp\n{body}");
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response_body.len(),
                response_body
            );
            stream
                .write_all(response.as_bytes())
                .expect("response should be written");
        });
        (
            CoderEndpoint {
                host: CODER_ENDPOINT_HOST.to_string(),
                port,
                path: CODER_ENDPOINT_PATH.to_string(),
            },
            rx,
            handle,
        )
    }

    fn start_json_test_server(
        response_bodies: Vec<String>,
    ) -> (CoderEndpoint, mpsc::Receiver<String>, thread::JoinHandle<()>) {
        let listener = TcpListener::bind((CODER_ENDPOINT_HOST, 0)).expect("listener should bind");
        let port = listener.local_addr().expect("local addr should exist").port();
        let (tx, rx) = mpsc::channel();
        let handle = thread::spawn(move || {
            for response_body in response_bodies {
                let (mut stream, _) = listener.accept().expect("connection should arrive");
                let body = read_http_request_body(&mut stream);
                tx.send(body).expect("request body should be captured");
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    response_body.len(),
                    response_body
                );
                stream
                    .write_all(response.as_bytes())
                    .expect("response should be written");
            }
        });
        (
            CoderEndpoint {
                host: CODER_ENDPOINT_HOST.to_string(),
                port,
                path: "/api/generate".to_string(),
            },
            rx,
            handle,
        )
    }

    fn start_fetch_server() -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind((CODER_ENDPOINT_HOST, 0)).expect("listener should bind");
        let port = listener.local_addr().expect("local addr should exist").port();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("connection should arrive");
            let mut request = [0_u8; 1024];
            let _ = stream.read(&mut request).expect("request should be readable");
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                TEST_FETCH_BODY.len(),
                TEST_FETCH_BODY
            );
            stream
                .write_all(response.as_bytes())
                .expect("response should be written");
        });
        (format!("http://{CODER_ENDPOINT_HOST}:{port}/page"), handle)
    }

    fn read_http_request_body(stream: &mut TcpStream) -> String {
        let mut request = Vec::new();
        let mut chunk = [0_u8; 1024];
        let separator = CODER_RESPONSE_SEPARATOR.as_bytes();
        let mut header_end = None;
        let mut content_length = None;

        loop {
            let bytes_read = stream.read(&mut chunk).expect("request should be readable");
            if bytes_read == 0 {
                break;
            }
            request.extend_from_slice(&chunk[..bytes_read]);

            if header_end.is_none() {
                header_end = request
                    .windows(separator.len())
                    .position(|window| window == separator)
                    .map(|index| index + separator.len());

                if let Some(end_index) = header_end {
                    let headers = String::from_utf8_lossy(&request[..end_index - separator.len()]);
                    content_length = headers.lines().find_map(|line| {
                        let lower = line.to_ascii_lowercase();
                        lower
                            .strip_prefix("content-length:")
                            .and_then(|value| value.trim().parse::<usize>().ok())
                    });
                }
            }

            if let (Some(end_index), Some(expected_length)) = (header_end, content_length) {
                if request.len() >= end_index + expected_length {
                    return String::from_utf8_lossy(
                        &request[end_index..end_index + expected_length],
                    )
                    .to_string();
                }
            }
        }

        String::new()
    }

    #[test]
    fn resolve_workspace_path_rejects_relative_parent_traversal() {
        let root = create_test_dir();
        let sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let error = sidebar
            .resolve_workspace_path("../secret.txt", CODER_ATTACH_ERROR)
            .expect_err("parent traversal should fail");

        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert!(error.to_string().contains(CODER_PARENT_DIR_ERROR));
    }

    #[test]
    fn resolve_workspace_path_rejects_absolute_path_outside_workspace() {
        let root = create_test_dir();
        let outside = create_test_dir();
        let outside_file = outside.join(TEST_FILE_NAME);
        fs::write(&outside_file, TEST_ATTACHMENT_TEXT).expect("outside attachment should exist");
        let sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let error = sidebar
            .resolve_workspace_path(&outside_file.display().to_string(), CODER_ATTACH_ERROR)
            .expect_err("outside workspace path should fail");

        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert!(error.to_string().contains(CODER_OUTSIDE_WORKSPACE_ERROR));
    }

    #[cfg(unix)]
    #[test]
    fn resolve_workspace_path_rejects_symlink_escape() {
        use std::os::unix::fs::symlink;

        let root = create_test_dir();
        let outside = create_test_dir();
        symlink(&outside, root.join("escape")).expect("symlink should be created");
        let sidebar = CoderSidebar::new(&root, None, CoderEndpoint::default(), String::new(), true, "2048".to_string(), 1, crate::config::ShortcutBindings::default(), crate::config::ShortcutBindings::default(), 0.8, 0.5, 0.2, "parsed".to_string());

        let error = sidebar
            .resolve_workspace_path("escape/new.txt", CODER_ATTACH_ERROR)
            .expect_err("symlink escape should fail");

        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert!(error.to_string().contains(CODER_OUTSIDE_WORKSPACE_ERROR));
    }

