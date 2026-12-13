//! Consuming bytes advances a cursor. Only a socket refill can move unread
//! bytes, including split chunk lengths and incomplete header lines.
#[derive(Default)]
pub(super) struct Pending {
    bytes: Vec<u8>,
    start: usize,
}

impl Pending {
    pub(super) fn reset(&mut self) -> &mut Vec<u8> {
        self.start = 0;
        self.bytes.clear();
        &mut self.bytes
    }

    pub(super) fn unread(&self) -> &[u8] {
        &self.bytes[self.start..]
    }

    pub(super) fn consume(&mut self, count: usize) {
        debug_assert!(count <= self.unread().len());
        self.start += count;
    }

    pub(super) fn append(&mut self, chunk: &[u8]) {
        if self.start != 0 {
            self.bytes.drain(..self.start);
            self.start = 0;
        }
        self.bytes.extend_from_slice(chunk);
    }
}

#[cfg(test)]
mod tests {
    use super::Pending;

    #[test]
    fn small_reads_do_not_move_the_remaining_bytes() {
        let mut input = Pending::default();
        input.append(&[7; 8192]);
        let end = input.unread().as_ptr_range().end;
        for _ in 0..8192 {
            input.consume(1);
            assert_eq!(input.unread().as_ptr_range().end, end);
        }
        input.append(b"old\r\n1");
        input.consume(5);
        input.append(b"0\r\n");
        assert_eq!(input.unread(), b"10\r\n");
    }
}
