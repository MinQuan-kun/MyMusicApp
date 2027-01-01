use anyhow::{Result, ensure};
use std::{
    io::{Read, Write},
    sync::atomic::{AtomicBool, Ordering},
};

pub fn copy(
    input: &mut impl Read,
    output: &mut impl Write,
    cancel: &AtomicBool,
    limit: u64,
) -> Result<u64> {
    let mut bytes = [0u8; 65536];
    let mut total = 0;
    loop {
        ensure!(!cancel.load(Ordering::Relaxed), "Đã hủy thao tác");
        let n = input.read(&mut bytes)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        ensure!(total <= limit, "Tệp vượt kích thước cho phép");
        output.write_all(&bytes[..n])?;
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canceled_copy_does_not_write_and_size_limit_is_enforced() {
        let mut output = vec![];
        assert!(copy(&mut &b"data"[..], &mut output, &AtomicBool::new(true), 100).is_err());
        assert!(output.is_empty());
        assert!(copy(&mut &b"data"[..], &mut output, &AtomicBool::new(false), 3).is_err());
        assert!(output.is_empty());
    }
}
