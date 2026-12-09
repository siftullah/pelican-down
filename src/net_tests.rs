//! Proxies and FTP against small servers on this computer.
use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

const BODY: &[u8] = b"0123456789abcdefghijABCDEFGHIJ";
type Log = Arc<Mutex<Vec<String>>>;

/// Answers each connection with `f` until the test ends.
fn serve(f: impl Fn(TcpStream, &Log) -> Option<()> + Send + Sync + 'static) -> (u16, Log) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let log = Log::default();
    let (f, g) = (Arc::new(f), log.clone());
    std::thread::spawn(move || {
        for s in l.incoming().flatten().take(20) {
            let (f, g) = (f.clone(), g.clone());
            std::thread::spawn(move || f(s, &g));
        }
    });
    (port, log)
}
fn http(s: &mut TcpStream, log: &Log) -> Option<()> {
    let mut r = BufReader::new(s.try_clone().ok()?);
    let mut all = String::new();
    while !all.ends_with("\r\n\r\n") {
        if r.read_line(&mut all).ok()? == 0 {
            return None;
        }
    }
    log.lock().unwrap().push(all.clone());
    if all.starts_with("CONNECT") {
        return write!(s, "HTTP/1.1 502 No\r\nContent-Length: 0\r\n\r\n").ok();
    }
    write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", BODY.len()).ok()?;
    s.write_all(BODY).ok()
}
fn manual(kind: &str, port: u16) -> Options {
    Options { proxy: ProxyMode::Manual, proxy_type: kind.into(), proxy_host: "127.0.0.1".into(), proxy_port: port, proxy_user: "me".into(), proxy_pass: Secret("p w".into()), ..Default::default() }
}
fn read(o: &Options, url: &str) -> Result<Vec<u8>, NetErr> {
    let c = client(o).unwrap();
    let mut v = vec![];
    open(&c, &Req { url: url.into(), ..Default::default() }, 0, None, "")?.body.read_to_end(&mut v).unwrap();
    Ok(v)
}

#[test]
fn http_proxy() {
    let (port, log) = serve(|mut s, g| http(&mut s, g));
    let o = manual("http", port);
    assert_eq!(read(&o, "http://files.invalid/a.bin").unwrap(), BODY);
    let t = log.lock().unwrap()[0].to_lowercase();
    assert!(t.starts_with("get http://files.invalid/a.bin http/1.1"), "{t}");
    assert!(t.contains("proxy-authorization: basic bwu6ccb3"), "{t}");
    // a secure address asks for a tunnel
    assert!(read(&o, "https://files.invalid/a.bin").is_err());
    assert!(log.lock().unwrap().iter().any(|l| l.starts_with("CONNECT files.invalid:443")));
    // and a site on the list goes directly
    let n = log.lock().unwrap().len();
    assert!(read(&Options { proxy_skip: "files.invalid".into(), ..o }, "http://files.invalid/a.bin").is_err());
    assert_eq!(log.lock().unwrap().len(), n);
}
#[test]
fn helper_https_only() {
    let (port, log) = serve(|mut s, g| http(&mut s, g));
    let o = Options { proxy: ProxyMode::None, ..Default::default() };
    let url = format!("http://127.0.0.1:{port}/a.bin");
    // the person's own downloads may be plain http, the video helper's may not
    assert_eq!(read(&o, &url).unwrap(), BODY);
    for follow in [true, false] {
        let e = helper_client(&o, follow).unwrap().get(&url).send().unwrap_err();
        assert!(e.is_builder(), "{e}");
    }
    assert_eq!(log.lock().unwrap().len(), 1);
}
#[test]
fn socks_proxy() {
    let (port, log) = serve(|mut s, g| {
        let mut b = [0u8; 2];
        s.read_exact(&mut b).ok()?;
        let mut m = vec![0; b[1] as usize];
        s.read_exact(&mut m).ok()?;
        s.write_all(&[5, 2]).ok()?;
        // the name and password, each after its length
        for k in 0..2 {
            let mut h = [0u8; 2];
            if k == 0 { s.read_exact(&mut h).ok()? } else { s.read_exact(&mut h[1..]).ok()? }
            let mut t = vec![0; h[1] as usize];
            s.read_exact(&mut t).ok()?;
            g.lock().unwrap().push(String::from_utf8(t).ok()?);
        }
        s.write_all(&[1, 0]).ok()?;
        let mut h = [0u8; 5];
        s.read_exact(&mut h).ok()?;
        let mut t = vec![0; h[4] as usize + 2];
        s.read_exact(&mut t).ok()?;
        t.truncate(h[4] as usize);
        g.lock().unwrap().push(String::from_utf8(t).ok()?);
        s.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).ok()?;
        http(&mut s, g)
    });
    assert_eq!(read(&manual("socks5h", port), "http://files.invalid/a.bin").unwrap(), BODY);
    let l = log.lock().unwrap();
    assert_eq!(l[..3], ["me", "p w", "files.invalid"]);
    assert!(l[3].starts_with("GET /a.bin "));
}

fn ftp(s: TcpStream, log: &Log) -> Option<()> {
    let mut w = s.try_clone().ok()?;
    let r = BufReader::new(s);
    let (mut from, mut data, mut back) = (0usize, None, None);
    write!(w, "220 hello\r\n").ok()?;
    for l in r.lines().map_while(Result::ok) {
        log.lock().unwrap().push(l.clone());
        let (cmd, arg) = l.split_once(' ').unwrap_or((&l, ""));
        match cmd {
            "USER" => write!(w, "331 ok\r\n"),
            "PASS" if arg == "bad" => write!(w, "530 no\r\n"),
            "PASS" => write!(w, "230 ok\r\n"),
            "SIZE" if arg.contains("gone") => write!(w, "550 no\r\n"),
            "SIZE" => write!(w, "213 {}\r\n", BODY.len()),
            "REST" => {
                from = arg.parse().ok()?;
                write!(w, "350 ok\r\n")
            }
            "PASV" => {
                let l = TcpListener::bind("127.0.0.1:0").ok()?;
                let p = l.local_addr().ok()?.port();
                data = Some(l);
                // the address of a network behind a router
                write!(w, "227 Entering Passive Mode (10,99,0,1,{},{})\r\n", p >> 8, p & 255)
            }
            "PORT" => {
                let n: Vec<u16> = arg.split(',').filter_map(|x| x.parse().ok()).collect();
                back = Some(n[4] << 8 | n[5]);
                write!(w, "200 ok\r\n")
            }
            "RETR" if arg.contains("gone") => write!(w, "550 no\r\n"),
            "RETR" => {
                write!(w, "150 go\r\n").ok()?;
                let mut d = match (data.take(), back.take()) {
                    (Some(l), _) => l.accept().ok()?.0,
                    (_, p) => TcpStream::connect(("127.0.0.1", p?)).ok()?,
                };
                d.write_all(&BODY[from..]).ok()?;
                drop(d);
                write!(w, "226 done\r\n")
            }
            _ => write!(w, "200 ok\r\n"),
        }
        .ok()?;
    }
    Some(())
}
#[test]
fn ftp_files() {
    let (port, log) = serve(ftp);
    let c = client(&Options { proxy: ProxyMode::None, ..Default::default() }).unwrap();
    let get = |path: &str, pass: &str, from, ftp_active| {
        let r = Req { url: format!("ftp://127.0.0.1:{port}{path}"), user: "me".into(), pass: pass.into(), ftp_active, ..Default::default() };
        open(&c, &r, from, None, "").map(|mut o| {
            let mut v = vec![];
            o.body.read_to_end(&mut v).unwrap();
            (v, o.size, o.ranged, o.name.unwrap())
        })
    };
    for active in [false, true] {
        assert_eq!(get("/dir/a%20b.bin", "x", 0, active).unwrap(), (BODY.to_vec(), Some(30), true, "a b.bin".into()), "active {active}");
        assert_eq!(get("/dir/a%20b.bin", "x", 10, active).unwrap().0, &BODY[10..]);
    }
    assert!(log.lock().unwrap().iter().any(|l| l == "RETR /dir/a b.bin"));
    assert!(matches!(get("/gone.bin", "x", 0, false), Err(NetErr::Fatal(_))));
    assert!(matches!(get("/a.bin", "bad", 0, false), Err(NetErr::Fatal(_))));
}
