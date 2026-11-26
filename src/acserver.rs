// running the tor daemon is your responsibility
use crate::{
    message::{MonosodiumGlutamate, whatitmean},
    *,
};
use std::{
    collections::HashSet, fs::File, io::{BufRead, BufReader, BufWriter, Error, ErrorKind, Write}, net::TcpListener,
};

const BINDING_ADDR: &str = "127.0.0.1:9050"; // change it if you want. this is the port that server listens from the onion service router. You can also, probably, change this to your publicly accesable ip.
const USR_HOSTNAME: &str = "irc.castellum.ns"; // no surprises // no, i am not going to add the onion address of the client
const VERSION: &str = env!("CARGO_PKG_VERSION");
const AVAIL_USR_MODES: &str = "aiwro0s"; // as u can see these are not implemented yet but planned...
const AVAIL_CHANNEL_MODES: &str = "0ovaimnqpsrtklbeI";

const MAX_SERIAL_ERRS: u32 = 10;

impl ACServer {
    pub fn new(unique_name: String) -> Result<ACServer> {
        let listener = TcpListener::bind(BINDING_ADDR)?;
        listener.set_nonblocking(true)?;
        let mut room_list = RoomList::new();
        room_list.new_room("Castellum".to_string());
        Ok(ACServer {
            servername: format!("{unique_name}.altum.castellum"),
            date: today(),
            listener: listener,
            conns: ConnList::new(),
            rooms: room_list,
        })
    }

    pub fn run(&mut self) -> Result<()> {
        // accept connections - get message - process messages and reply
        let mut logit_handle = None;
        let mut err_limiting: u32 = 0; // only for accept calls
        let mut quits: Vec<Id> = Vec::new();
        let mut sendings: Vec<(Id, String)> = Vec::new();
        let mut registers: Vec<usize> = Vec::new();
        let mut replies: Vec<(Id, String)> = Vec::new();
        let mut line_buf: Vec<u8> = Vec::with_capacity(512); // expansions possible
        loop {
            // accepting connections
            if self.conns.is_empty() {
                let tcp = self.accept_blocking(&mut logit_handle)?;
                self.conns.add_unreg(tcp);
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
                            return Err(Error::other(format!("Tcp accept calls failed one after another {MAX_SERIAL_ERRS} times")).into());
                        }
                    }
                }
            }
            // getting messages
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
            // process messages and reply
            // connection registration
            for (cli_id, cli) in &mut self.conns.unreg_clis {
                match cli.tcp.read_line(&mut cli.msg_buffer) {
                    Ok(n) => {
                        if n == 0 {
                            continue;
                        }
                        match whatitmean(&cli.msg_buffer) {
                            Ok(m) => {
                                if "NICK".eq_ignore_ascii_case(m.command) {
                                    if m.params[0].is_empty() {
                                        let _ = write!(cli.tcp.get_mut(), ":{} 431\r\n", self.servername); // ERR_NONICKNAMEGIVEN
                                    } else if self.conns.nick_id.contains_key(m.params[0]) {
                                        let _ = write!(cli.tcp.get_mut(), ":{} 433 {}\r\n", self.servername, m.params[0]); // ERR_NICKNAMEINUSE
                                    } else if !m.is_nicname_valid() {
                                        let _ = write!(cli.tcp.get_mut(), ":{} 432 {}\r\n", self.servername, m.params[0]); // ERR_ERRONEUSNICKNAME
                                    } else if cli.modes.contains('r') {
                                        let _ = write!(cli.tcp.get_mut(), ":{} 484\r\n", self.servername); // ERR_RESTRICTED, this is impossible on connection registration state but checking it just in case :/
                                    } else {
                                        cli.nickname = m.params[0].to_string();
                                    }
                                    // ERR_UNAVAILRESOURCE and ERR_NICKCOLLISION replies are not handled because mechanisms corresponding to them are not implemented yet
                                } else if !cli.nickname.is_empty() && "USER".eq_ignore_ascii_case(m.command) {
                                    if m.params[0].is_empty() | m.params[2].is_empty() | m.trailing.is_empty() {
                                        let _ = write!(cli.tcp.get_mut(), ":{} 461 {}\r\n", self.servername, m.command); // ERR_NEEDMOREPARAMS
                                    } else if !matches!(m.params[1], "0" | "4" | "8" | "12") {
                                        let _ = write!(cli.tcp.get_mut(), ":{} 461 {} :undefined mode parameter\r\n", self.servername, m.command);
                                    } else {
                                        match m.params[1] {
                                            "4" => cli.modes.push('w'),
                                            "8" => cli.modes.push('i'),
                                            "12" => {
                                                cli.modes.push('w');
                                                cli.modes.push('i');
                                            }
                                            _ => debug_assert!(logit2("Bug: while processing USER command", &mut logit_handle).is_ok()),
                                        }
                                        cli.username = m.params[0].to_string();
                                        cli.realname = m.trailing.to_string();
                                        registers.push(*cli_id);
                                    }
                                }
                            }
                            Err(MonosodiumGlutamate::Bullshit) => { /*silently ignored*/ }
                            Err(MonosodiumGlutamate::ExpectedCRLF) => {
                                let s = logit2("Possible Bug: expected crlf, whereas message is fully read", &mut logit_handle);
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
            while let Some(cli_id) = registers.pop() {
                assert!(self.conns.register(&cli_id)); // is registering the user before telling them they are accepted a bad implementation?
                let cli = self.conns.clis.get_mut(&cli_id).unwrap();
                let stream = cli.tcp.get_mut();
                let servername = &self.servername;
                let (nick, usr) = (&cli.nickname, &cli.username);
                let _ = write!(stream, ":{servername} 001 :Welcome to castellum, {nick}!{usr}@{USR_HOSTNAME}\r\n");
                let _ = write!(stream, ":{servername} 002 :Your castellum is {servername} with version of {VERSION}\r\n");
                let _ = write!(stream, ":{servername} 003 :built at {}\r\n", self.date);
                let _ = write!(stream, ":{servername} 004 {servername} {VERSION} {AVAIL_USR_MODES} {AVAIL_CHANNEL_MODES}\r\n");
            }
            // relay part, or something like that you got it.
            while let Some((cli_id, mut message)) = sendings.pop() {
                // amount of indentations are killing me
                match whatitmean(&message) {
                    Ok(m) => {
                        if "PRIVMSG".eq_ignore_ascii_case(m.command) {
                            let msg_target = m.params[0];
                            let servername = &self.servername;
                            let cli = self.conns.clis.get_mut(&cli_id).unwrap();
                            let stream = cli.tcp.get_mut();
                            if msg_target.is_empty() {
                                let _ = write!(stream, ":{servername} 411\r\n");
                            } else if let Some(cli2id) = self.conns.nick_id.get(msg_target) {
                                let sender = self.conns.clis.get(&cli_id).unwrap(); // THIS MAY PANIC if quits get processed before sendings. and i am not gonna fix it
                                line_buf.clear();
                                let _ = write!(&mut line_buf, ":{}!{}@{} PRIVMSG {} :{}\r\n", sender.nickname, sender.username, USR_HOSTNAME, msg_target, m.trailing);
                                if let Err(e) = self.conns.clis.get_mut(&cli2id).unwrap().tcp.get_mut().write_all(&line_buf) {
                                    debug_assert!(logit2(e, &mut logit_handle).is_ok());
                                }
                            } else if let Some(room) = self.rooms.rooms.get(msg_target) {
                                if (!room.modes.contains('n') | room.people.contains_key(&cli_id)) && !room.banlist.contains(&cli_id) && (!room.modes.contains('m') | room.people.get(&cli_id).unwrap_or(&"".to_string()).contains(['m', 'v'])) {
                                    for room_cli in &room.people {
                                        let sender = self.conns.clis.get_mut(&cli_id).unwrap();
                                        line_buf.clear();
                                        let _ = write!(&mut line_buf, ":{}!{}@{} PRIVMSG {} :{}\r\n", sender.nickname, sender.username, USR_HOSTNAME, msg_target, m.trailing);
                                        if let Err(e) = self.conns.clis.get_mut(room_cli.0).unwrap().tcp.get_mut().write_all(&line_buf) {
                                            debug_assert!(logit2(e, &mut logit_handle).is_ok());
                                        }
                                    }
                                } else {
                                    let _ = write!(stream, ":{servername} 404 {}\r\n", msg_target);
                                }
                            } else {
                                let _ = write!(stream, ":{servername} 401 {}\r\n", msg_target);
                            }
                        } else if "NICK".eq_ignore_ascii_case(m.command) {
                        }
                    }
                    Err(MonosodiumGlutamate::Bullshit) => { /*silently ignored*/ }
                    Err(MonosodiumGlutamate::ExpectedCRLF) => {
                        let s = logit2("Possible Bug: expected crlf, whereas message is fully_read", &mut logit_handle);
                        debug_assert!(s.is_ok(), "shit... {:?}", s);
                    }
                }
                message.clear();
                self.conns.clis.get_mut(&cli_id).unwrap().msg_buffer = message;
            }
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
    fn get_nickname(&self, id: &usize) -> Option<&String> {
        if let Some(cli) = self.conns.clis.get(id) {
            return Some(&cli.nickname);
        }
        None
    }
    fn get_valuables(&self, id: &usize) -> Option<(&String, &String, &String)> {
        if let Some(cli) = self.conns.clis.get(id) {
            return Some((&cli.nickname, &cli.username, &cli.realname));
        }
        None
    }
    fn get_username(&self, id: &usize) -> Option<&String> {
        if let Some(cli) = self.conns.clis.get(id) {
            return Some(&cli.username);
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
                msg_buffer: String::with_capacity(512),
                modes: String::new(),
            },
        );
    }
    fn register(&mut self, id: &Id) -> bool {
        if let Some(entrant) = self.unreg_clis.get(id)
            && !self.clis.contains_key(id)
        {
            if !entrant.nickname.is_empty() && !entrant.username.is_empty() && !entrant.realname.is_empty() {
                let good_boi = self.unreg_clis.remove(id).unwrap();
                self.nick_id.insert(good_boi.nickname.clone(), *id);
                self.clis.insert(*id, good_boi);
                return true;
            }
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
    realname: String,   // i never liked the concept of realname, but i won't bother with going against specifications
    msg_buffer: String, // the reason for a message buffer is that when taking messages, messages may not fully read(bool fully_read was a thing about few commits ago) and taking this as an acceptable state; maybe io calls maybe client based problems, there is no guarentee incoming message is not incomplete. Also kinda having double buffers for a single message is sickening me very.
    modes: String,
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
    regs: std::collections::hash_map::IterMut<'a, usize, CliData>,   // registered ones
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
    fn new_room(&mut self, mut name: String) {
        if !name.starts_with('#') {
            name.insert(0, '#');
        }
        self.rooms.insert(
            name,
            Room {
                people: HashMap::new(),
                modes: String::new(),
                banlist: HashSet::new(),
            },
        );
    }
}
type UsrModes = String;
struct Room {
    people: HashMap<Id, UsrModes>,
    modes: String,
    banlist: HashSet<Id>,
}
