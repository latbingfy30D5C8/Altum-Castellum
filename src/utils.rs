use std::{
    fmt::Debug,
    fs::File,
    io::{self, BufWriter, Write},
    time::{self, UNIX_EPOCH},
};

pub mod message;

pub fn u8_to_hex(byte: u8) -> String {
    let mut hex = String::new();
    let first_4_digit = byte & 0xF;
    let last_4_digit = byte >> 4;
    // i believe there is a way to remove the if block but i didn't figure it out yet
    if last_4_digit < 10 {
        String::push(&mut hex, (last_4_digit + 48) as char);
    } else {
        String::push(&mut hex, (last_4_digit + 87) as char);
    }
    if first_4_digit < 10 {
        String::push(&mut hex, (first_4_digit + 48) as char);
    } else {
        String::push(&mut hex, (first_4_digit + 87) as char);
    }
    hex
}

// use the logit2, this sucks
// How To Use: Give the message and if your first time give the handle None. Opens a new "log" file if never opened(handle = None). Takes the ownership of the writer and gives you back. You can drop handle to flush the logs manually.
pub fn logit(msg: impl Debug, handle: Option<BufWriter<File>>) -> Result<BufWriter<File>, io::Error> {
    if handle.is_none() {
        let fileus = File::options().append(true).create(true).open("log")?;
        let mut buffer = BufWriter::with_capacity(2173, fileus);
        writeln!(&mut buffer, "{:?}", msg)?; // i regret write_all
        return Ok(buffer);
    }
    let mut buffer = handle.unwrap(); // mysterious space rays can kiss my ass
    writeln!(&mut buffer, "{:?}", msg)?;
    Ok(buffer)
}

pub fn logit2(msg: impl Debug, handle: &mut Option<BufWriter<File>>) -> io::Result<()> {
    match handle {
        Some(h) => {
            writeln!(h, "{:?}", msg)?;
            return Ok(());
        }
        None => {
            let fileus = File::options().append(true).create(true).open("log")?;
            let mut buffer = BufWriter::with_capacity(2173, fileus);
            writeln!(&mut buffer, "{:?}", msg)?; // i regret write_all, still
            *handle = Some(buffer);
            return Ok(());
        }
    }
}
// i believed existence of BufWriter will be more efficent. but here it is i am leaving this function for simplicity, whatever
pub fn logit3(msg: impl Debug) -> io::Result<()>{
    let mut fileus = File::options().append(true).create(true).open("log")?;
    writeln!(fileus, "{:?}", msg)?;
    return Ok(());
}
// actually a trait version of logit can be more comfortable

pub fn today() -> String {
    let time: u64 = match time::SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(t) => t.as_secs(),
        Err(_) => return String::from("ancient times"),
    };
    const YEAR_AS_SECS: u64 = 31556925; // taking a year as 365 days, 5 hours, 48 minutes and 45 secs. meaning 31.556.925 seconds
    let year: u64 = 1970 + time / YEAR_AS_SECS;
    let mut month: u64 = 1;
    let mut days: u64 = time % YEAR_AS_SECS / 86400;
    while days > 31 {
        if matches!(month, 2 | 4 | 6 | 9 | 11) {
            if month == 2 {
                if year % 4 == 0 {
                    if year % 100 == 0 {
                        if year % 400 == 0 {
                            days -= 29;
                        } else {
                            days -= 28;
                        }
                    } else {
                        days -= 29;
                    }
                } else {
                    days -= 28;
                }
            } else {
                days -= 30;
            }
        } else {
            days -= 31;
        }
        month += 1;
    }
    format!("{days}.{month}.{year}")
}
