// warning: this module is infected by my slowly fading sanity, hard to read code ahead.
use std::{error, fmt};

// i hate this creation of mine
pub fn whatitmean(msg: &str) -> Result<IRCMessage<'_>, MonosodiumGlutamate> {
    // no tags 'cause why would i. max parameters is 14, with trailing 15. idk if some client can even send a message with 15 parameters without trailing, i hope this never happens. there is a chance it may panic, we'll see // parameter array making me sick, or the uni is idk whatever.
    let mut refined_and_rich_in_iode_salt = IRCMessage {
        prefix: "",
        command: "",
        params: [""; 14],
        trailing: "",
    }; // 29.10.2026 itibarıyla iyotlu rafine tuz sudan daha ucuz amınakoyim. tuz sudan nasıl daha ucuz olabilir amk ya, yani üretirken bile su harcanmıyomu amk sikm böyle işi
    let mut message = msg;
    if msg.starts_with(':') {
        let Some(splitted_msg) = msg.split_once(' ') else {
            return Err(MonosodiumGlutamate::Bullshit);
        };
        message = splitted_msg.1;
        refined_and_rich_in_iode_salt.prefix = splitted_msg.0;
    }
    let Some(splitted_msg) = message.split_once(' ') else {
        return Err(MonosodiumGlutamate::Bullshit);
    };
    message = splitted_msg.1;
    refined_and_rich_in_iode_salt.command = splitted_msg.0;
    let mut nth_param = 0;
    loop {
        if message.starts_with(':') {
            if message.ends_with("\r\n") {
                refined_and_rich_in_iode_salt.trailing = message[1..].trim_end();
                return Ok(refined_and_rich_in_iode_salt);
            } else {
                return Err(MonosodiumGlutamate::ExpectedCRLF);
            }
        }
        match message.split_once(' ') {
            // i don't like this block, feels error prone
            Some((splitted_param, leftover)) => {
                if refined_and_rich_in_iode_salt.params[0].is_empty() {
                    // remove the match, too much indents already
                    refined_and_rich_in_iode_salt.params[nth_param] = splitted_param;
                    nth_param += 1;
                } else {
                    let mut parameters = [""; 14];
                    parameters[0] = splitted_param;
                    refined_and_rich_in_iode_salt.params = parameters;
                    nth_param += 1;
                }
                message = leftover;
            }
            None => {
                if !message.ends_with("\r\n") {
                    return Err(MonosodiumGlutamate::ExpectedCRLF);
                }
                if refined_and_rich_in_iode_salt.params[0].is_empty() {
                    refined_and_rich_in_iode_salt.params[nth_param] = message.trim_end();
                    return Ok(refined_and_rich_in_iode_salt);
                } else {
                    let mut parameters = [""; 14];
                    parameters[0] = message.trim_end();
                    refined_and_rich_in_iode_salt.params = parameters;
                }
            }
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct IRCMessage<'a> {
    pub prefix: &'a str,
    pub command: &'a str,
    pub params: [&'a str; 14],
    pub trailing: &'a str,
}
impl IRCMessage<'_> {
    pub fn param_contains_wildcard_or_host(&self) -> bool {
        for x in self.params {
            if x.contains('?') | x.contains('*') {
                return true;
            } else if self.command.eq_ignore_ascii_case("PRIVMSG") | self.command.eq_ignore_ascii_case("NOTICE") && x.contains('#') | x.contains('$') {
                return true;
            }
            if x.is_empty() {
                return false;
            }
        }
        false
    }
    // needs revision, also big o is sad btw
    // actually max. nickname length is specified as 9 characters, but i am going to ignore it 'cause it's boring
    // Especially designed for ERR_ERRONEUSNICKNAME check. Do not forget that checks are in utf-8 not ascii, meaning, a nickname like: الله is completely valid.
    pub fn is_nicname_valid(&self) -> bool {
        let nick = self.params[0];
        if nick.len() > 999 {
            return false;
        }
        let mut chars = nick.chars();
        match chars.next() {
            Some(c) => {
                if !c.is_alphabetic() | !matches!(c, '[' | ']' | '\\' | '`' | '_' | '^' | '{' | '|' | '}' | '-') {
                    return false;
                }
            }
            None => return false,
        }
        for c in chars {
            if !c.is_alphanumeric() | !matches!(c, '[' | ']' | '\\' | '`' | '_' | '^' | '{' | '|' | '}') {
                return false;
            }
        }
        true
    }
    // for privmsg
    pub fn is_channel(&self) -> bool {
        self.params[0].starts_with(['#', '&', '+', '!'])
    }
}

// i make it mean less possible as. Praise me, the fool. Conscious wrong behavior and the self acceptance of it is the biggest sin. Can I down the wine now? fuck fuckcujc
#[derive(Debug)]
pub enum MonosodiumGlutamate {
    Bullshit,
    ExpectedCRLF,
}
impl fmt::Display for MonosodiumGlutamate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MonosodiumGlutamate::Bullshit => write!(f, "Bullshit"),
            MonosodiumGlutamate::ExpectedCRLF => write!(f, "ExpectedCRLF"),
        }
    }
}
impl error::Error for MonosodiumGlutamate {}
