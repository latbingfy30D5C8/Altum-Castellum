// running the tor daemon is your responsibility
use crate::{
    message::{MonosodiumGlutamate, whatitmean},
    *,
};
use std::{
    collections::HashSet,
    fs::File,
    io::{BufRead, BufReader, BufWriter, Error, ErrorKind, Write},
    net::TcpListener,
};

const BINDING_ADDR: &str = "127.0.0.1:9050"; // change it if you want. this is the port that server listens from the onion service router. You can also, probably, change this to your publicly accesable ip.
const SERVER_MASK: &str = "castellum"; // @castellum // remember that even if it's called a mask it is not masking anything instead of just being a name. the altum castellum works at the back of an onion address, so i can't and i don't see a reason for any kind of masking.

const MAX_SERIAL_ERRS: u32 = 10;

impl ACServer {
    pub fn new() -> Result<ACServer> {
        let listener = TcpListener::bind(BINDING_ADDR)?;
        listener.set_nonblocking(true)?;
        let mut room_list = RoomList::new();
        room_list.new_room("Castellum".to_string());
        Ok(ACServer {
            listener: listener,
            conns: ConnList::new(),
            rooms: room_list,
        })
    }
    pub fn run(&mut self) -> Result<()> {
        // accept connections - get message - process message - send messages
        // accept connections: iterate on conns, store fds and quits, process them after conns ends THEN you can create new iter
        let mut logit_handle = None;
        let mut err_limiting: u32 = 0; // only for accept calls
        let mut new_connections: Vec<TcpStream> = Vec::new();
        let mut quits: Vec<Id> = Vec::new();
        let mut sendings: Vec<(Id, String)> = Vec::new();
        loop {
            for (cli_id, cli) in &mut self.conns.clis {
                // It’s not that i didn’t think about while let ... clis.keys() kind of loop would be more compact
                match self.listener.accept() {
                    Err(b) if b.kind() == ErrorKind::WouldBlock => {
                        err_limiting = 0;
                    }
                    Ok((stream, _)) => {
                        stream.set_nonblocking(true)?;
                        new_connections.push(stream);
                        err_limiting = 0;
                    }
                    Err(e) => {
                        let _ = logit2(e, &mut logit_handle);
                        err_limiting += 1;
                        if err_limiting >= MAX_SERIAL_ERRS {
                            return Err(Error::other(format!(
                                "Tcp accept calls failed one after another {MAX_SERIAL_ERRS} times"
                            ))
                            .into());
                        }
                    }
                }

                match cli.tcp.read_line(&mut cli.msg_buffer) {
                    Ok(n) => {
                        // as the docs stated, Ok(0) is EoF and EoF is not \n
                        if n != 0 {
                            sendings.push((*cli_id, std::mem::take(&mut cli.msg_buffer))); // taken msg_buffer is not gonna dropped
                        }
                    }
                    Err(e) => {
                        if e.kind() != ErrorKind::WouldBlock {
                            let _ = logit2(e, &mut logit_handle);
                        }
                    }
                }
            }
            while let Some((cli_id, mut message)) = sendings.pop() {
                // amount of indentations killing me
                match whatitmean(&message) {
                    Ok(m) => {
                        if "PRIVMSG".eq_ignore_ascii_case(m.command) {
                            let msg_target = m.params[0];
                            if m.param_contains_wildcard_or_host() {
                                // masks are not implemented yet
                            } else {
                                if let Some(cli2id) = self.conns.nick_id.get(msg_target) {
                                    if cli_id != *cli2id {
                                        let [sender, receiver] = self
                                            .conns
                                            .clis
                                            .get_disjoint_mut([&cli_id, cli2id])
                                            .map(|c| c.unwrap());
                                        if let Err(e) = write!(
                                            receiver.tcp.get_mut(),
                                            ":{}!{}@{} PRIVMSG {} :{}\r\n",
                                            sender.nickname,
                                            sender.username,
                                            SERVER_MASK,
                                            msg_target,
                                            m.trailing,
                                        ) {
                                            debug_assert!(logit2(e, &mut logit_handle).is_ok());
                                        }
                                    } else {
                                        let why_are_u_sending_a_message_to_yourself =
                                            self.conns.clis.get_mut(&cli_id).unwrap();
                                        if let Err(e) = write!(
                                            why_are_u_sending_a_message_to_yourself.tcp.get_mut(),
                                            ":{}!{}@{} PRIVMSG {} :{}\r\n",
                                            why_are_u_sending_a_message_to_yourself.nickname,
                                            why_are_u_sending_a_message_to_yourself.username,
                                            SERVER_MASK,
                                            msg_target,
                                            m.trailing,
                                        ) {
                                            debug_assert!(logit2(e, &mut logit_handle).is_ok());
                                        }
                                    }
                                }
                            }
                        } else if "NICK".eq_ignore_ascii_case(m.command) {
                        }
                    }
                    Err(MonosodiumGlutamate::Bullshit) => { /*silently ignored*/ }
                    Err(MonosodiumGlutamate::ExpectedCRLF) => {
                        let s = logit2(
                            "Possible Bug: expected crlf, whereas message is fully_read",
                            &mut logit_handle,
                        );
                        debug_assert!(s.is_ok(), "shit... {:?}", s);
                    }
                }
                message.clear();
                self.conns.clis.get_mut(&cli_id).unwrap().msg_buffer = message;
            }
            if self.conns.is_empty() {
                new_connections.push(self.accept_blocking(&mut logit_handle)?);
            }
            // process connection registratons and quits here
        }
    }

    fn accept_blocking(&mut self, logit_handle: &mut Option<BufWriter<File>>) -> Result<TcpStream> {
        self.listener.set_nonblocking(false)?;
        let conn = match self.listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(true)?;
                stream
            }
            Err(e) => {
                let _ = logit2(&e, logit_handle);
                return Err(e.into());
            }
        };
        self.listener.set_nonblocking(true)?;
        Ok(conn)
    }
    fn get_cli_mut(&mut self, nick: &str) -> Option<&mut CliData> {
        if let Some(i) = self.conns.nick_id.get(nick) {
            return self.conns.clis.get_mut(i);
        }
        None
    }
    fn get_cli(&self, nick: &str) -> Option<&CliData> {
        if let Some(i) = self.conns.nick_id.get(nick) {
            return self.conns.clis.get(i);
        }
        None
    }
}

type Id = usize;
pub(super) struct ConnList {
    clis: HashMap<Id, CliData>,
    nick_id: HashMap<String, Id>,
    id_c: usize, // id_counter for creating new id
}
impl ConnList {
    fn new() -> ConnList {
        ConnList {
            clis: HashMap::new(),
            nick_id: HashMap::new(),
            id_c: 0,
        }
    }
    fn add(&mut self, nick: String, client: CliData) {
        let id = self.new_id();
        self.clis.insert(id, client);
        self.nick_id.insert(nick, id);
    }
    fn new_id(&mut self) -> usize {
        let returning_id = self.id_c;
        self.id_c += 1;
        returning_id
    }
    fn is_empty(&self) -> bool {
        self.clis.is_empty()
    }
}
struct CliData {
    tcp: BufReader<TcpStream>,
    nickname: String,
    username: String,
    realname: String, // i never liked the concept of realname, but i won't bother with going against specifications
    msg_buffer: String,
}

pub(super) struct RoomList {
    rooms: HashMap<String, Room>,
}
impl RoomList {
    fn new() -> RoomList {
        let table = HashMap::new();
        RoomList { rooms: table }
    }
    fn new_room(&mut self, name: String) {
        self.rooms.insert(
            name,
            Room {
                people: HashMap::new(),
                modes: HashSet::new(),
            },
        );
    }
}
struct Room {
    people: HashMap<Id, HashSet<char>>, // id and modes
    modes: HashSet<char>,
}
