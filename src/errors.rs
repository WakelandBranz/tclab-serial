use thiserror::Error;

#[derive(Error, Debug)]
pub enum TclabError {
    #[error("serial port problem: {0}")]
    Serial(#[from] serialport::Error),
    #[error("read/write failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("board sent something that isn't a number: {0:?}")]
    BadReply(String),
    #[error("failed to find connected tclab board")]
    TclabNotFound,
    #[error("device didn't identify as a TCLab: {0:?}")]
    NotATclab(String),
    #[error("no reply from {0}, is the TCLab firmware loaded?")]
    NoResponse(String),
}
