//! The single-instance check the scripts lack (docs/rust-port/contracts/run-scripts.md, "Adds" 1): refuse to start
//! while something already listens on a broker port.

use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

/// Ports of the embedded broker: STOMP and OpenWire (also the `ActiveMQ Broker` of the MODIFF_VQ config).
pub const BROKER_PORTS: [u16; 2] = [61613, 61616];

/// The ports of `ports` on which `host` accepts a TCP connection within `timeout`.
pub fn busy_ports(host: &str, ports: &[u16], timeout: Duration) -> Vec<u16> {
    ports
        .iter()
        .copied()
        .filter(|&port| {
            (host, port)
                .to_socket_addrs()
                .into_iter()
                .flatten()
                .any(|addr| TcpStream::connect_timeout(&addr, timeout).is_ok())
        })
        .collect()
}

/// Why the launcher refuses to start.
pub fn refusal(busy: &[u16]) -> String {
    let ports: Vec<String> = busy.iter().map(u16::to_string).collect();
    format!(
        "Port {} already in use: another Greta (or another program) is running.\n\
         Only one Greta at a time (BUILD.md): stop it first.\n",
        ports.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    const QUICK: Duration = Duration::from_millis(500);

    #[test]
    fn a_listening_port_is_busy() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        assert_eq!(busy_ports("localhost", &[port], QUICK), [port]);
    }

    #[test]
    fn a_closed_port_is_free() {
        let port = {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.local_addr().unwrap().port()
        };
        assert!(busy_ports("localhost", &[port], QUICK).is_empty());
    }

    #[test]
    fn reports_only_the_busy_ones_in_order() {
        let a = TcpListener::bind("127.0.0.1:0").unwrap();
        let b = TcpListener::bind("127.0.0.1:0").unwrap();
        let (pa, pb) = (
            a.local_addr().unwrap().port(),
            b.local_addr().unwrap().port(),
        );
        let free = {
            let c = TcpListener::bind("127.0.0.1:0").unwrap();
            c.local_addr().unwrap().port()
        };
        assert_eq!(busy_ports("localhost", &[pb, free, pa], QUICK), [pb, pa]);
    }

    #[test]
    fn refusal_names_the_ports_and_the_rule() {
        assert_eq!(
            refusal(&[61613, 61616]),
            "Port 61613, 61616 already in use: another Greta (or another program) is running.\n\
             Only one Greta at a time (BUILD.md): stop it first.\n"
        );
    }
}
