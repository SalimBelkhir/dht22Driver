#[derive(Debug,PartialEq,Eq)]
pub enum DhtError<E> {
    Timeout,
    ChecksumMismatch,
    PinError(E),
}

//to turn enum members to actual error types so we can treat them correcly 
//using error handlers like '?' or 'unwrap()'

impl<E> From<E> for DhtError<E> {
    fn from(value: E) -> Self {
        Self::PinError(value)
    }
}