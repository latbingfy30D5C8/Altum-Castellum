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
        let mut logit_handle = None;
        let mut err_limiting: u32 = 0; // only for accept calls
        let mut quits: Vec<Id> = Vec::new();
        let mut sendings: Vec<(Id, String)> = Vec::new();
        loop {
            if self.conns.is_empty() {
                /* self.conns(CliData {
                    tcp: BufReader::new(self.accept_blocking(&mut logit_handle)?),
                    nickname: String::new(),
                    username: String::new(),
                    realname: String::new(),
                    msg_buffer: String::new(),
                    modes: Vec::new(),
                    is_registered: false,
                }); */
            }
            let len = self.conns.clis.len() + self.conns.unreg_clis.len();
            for _ in 0..len {
                match self.listener.accept() {
                    Err(b) if b.kind() == ErrorKind::WouldBlock => {
                        err_limiting = 0;
                    }
                    Ok((stream, _)) => {
                        stream.set_nonblocking(true)?;
                        self.conns.add_unreg(stream);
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
            }

            for (cli_id, cli) in &mut self.conns.clis {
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
            for (cli_id, cli) in &mut self.conns.unreg_clis {
                match cli.tcp.read_line(&mut cli.msg_buffer) {
                    Ok(n) => {
                        if n == 0 {
                            continue;
                        }
                        match whatitmean(&cli.msg_buffer) {
                            Ok(m) => {
                                if "NICK".eq_ignore_ascii_case(m.command) {
                                    cli.nickname = m.params[0].to_string();
                                } else if !cli.nickname.is_empty()
                                    && "USER".eq_ignore_ascii_case(m.command)
                                {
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
                    }
                    Err(e) => {
                        if e.kind() != ErrorKind::WouldBlock {
                            let _ = logit2(e, &mut logit_handle);
                        }
                    }
                }
            }

            while let Some((cli_id, mut message)) = sendings.pop() {
                // amount of indentations are killing me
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
            let mut i = 0;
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
    unreg_clis: HashMap<Id, CliData>,
}
impl ConnList {
    fn new() -> ConnList {
        ConnList {
            clis: HashMap::new(),
            nick_id: HashMap::new(),
            id_c: 0,
            unreg_clis: HashMap::new(),
        }
    }
    fn add(&mut self, nick: String, client: CliData) {
        let id = self.new_id();
        self.clis.insert(id, client);
        self.nick_id.insert(nick, id);
    }
    fn add_unreg(&mut self, tcp: TcpStream) {
        let id = self.new_id();
        self.unreg_clis.insert(
            id,
            CliData {
                tcp: BufReader::with_capacity(512, tcp),
                nickname: String::new(),
                username: String::new(),
                realname: String::new(),
                msg_buffer: String::new(),
                modes: Vec::new(),
                is_registered: false,
            },
        );
    }
    fn register(&mut self, id: &Id) -> bool {
        if let Some(entrant) = self.unreg_clis.get(id) {
            if !entrant.nickname.is_empty()
                && !entrant.username.is_empty()
                && !entrant.realname.is_empty()
            {}
        }
        false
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

pub struct CliData {
    tcp: BufReader<TcpStream>,
    nickname: String,
    username: String,
    realname: String, // i never liked the concept of realname, but i won't bother with going against specifications
    msg_buffer: String,
    modes: Vec<char>,
    is_registered: bool, // connection registration
}
impl<'a> IntoIterator for &'a mut ConnList {
    type Item = (&'a usize, &'a mut CliData);
    type IntoIter = IterMut<'a>;

    fn into_iter(self) -> Self::IntoIter {
        IterMut {
            regs: self.clis.iter_mut(),
            unregs: self.unreg_clis.iter_mut(),
        }
    }
}
pub struct IterMut<'a> {
    regs: std::collections::hash_map::IterMut<'a, usize, CliData>, // registered ones
    unregs: std::collections::hash_map::IterMut<'a, usize, CliData>, // unregistered ones
}
impl<'a> Iterator for IterMut<'a> {
    type Item = (&'a usize, &'a mut CliData);

    fn next(&mut self) -> Option<Self::Item> {
        let val = self.regs.next();
        if let None = val {
            return self.unregs.next();
        }
        val
    }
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

enum ConnRegistration {
    Success,
    NickInUse,
}
