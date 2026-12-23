//! Stands for Greta's Python scripts in the tests, as the core starts them:
//!     fake_script -u <script> <port>
//! Connects to the port, reads what it is sent line by line, and says on its error output what that was. To each line
//! it answers on its output with the next part of the file that `FAKE_SCRIPT` names (parts are separated by `--`), or
//! without that file with the line itself. The line `exit`, sent or as an answer, ends it, and so does the end of the
//! connection, unless it is busy: the answer `busy` never comes.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [unbuffered, script, port] = args.as_slice() else {
        panic!("{args:?}");
    };
    assert_eq!(unbuffered, "-u");
    assert!(std::path::Path::new(script).is_file(), "no {script}");
    let answers =
        std::env::var_os("FAKE_SCRIPT").map(|file| std::fs::read_to_string(file).unwrap());
    let mut answers = answers.as_deref().map(|text| text.split("--\n"));
    eprintln!("fake_script: {} for {script}", std::process::id());

    let stream = TcpStream::connect(("127.0.0.1", port.parse().unwrap())).unwrap();
    let mut lines = BufReader::new(stream);
    let mut line = Vec::new();
    while lines.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
        // ISO-8859-1.
        let text: String = line.iter().map(|&byte| char::from(byte)).collect();
        let text = text.trim_end_matches(['\r', '\n']);
        eprintln!("fake_script: got {text}");
        if text == "exit" {
            return;
        }
        let answer = match &mut answers {
            Some(answers) => answers.next().unwrap_or_default().to_string(),
            None => format!("{text}\n"),
        };
        if answer == "exit\n" {
            return;
        }
        if answer == "busy\n" {
            std::thread::sleep(std::time::Duration::from_secs(1000));
        }
        let mut output = std::io::stdout();
        output.write_all(answer.as_bytes()).unwrap();
        output.flush().unwrap();
        line.clear();
    }
}
