//! Lock-free ring buffer implementation

/// Generic lock-free ring buffer
pub struct RingBuffer<T: Clone> {
    data: Vec<T>,
    write_pos: usize,
    read_pos: usize,
    capacity: usize,
}

impl<T: Clone> RingBuffer<T> {
    /// Create new ring buffer with capacity
    pub fn new(capacity: usize, default: T) -> Self {
        Self {
            data: vec![default; capacity],
            write_pos: 0,
            read_pos: 0,
            capacity,
        }
    }

    /// Push item
    pub fn push(&mut self, item: T) -> bool {
        if self.is_full() {
            return false;
        }
        self.data[self.write_pos] = item;
        self.write_pos = (self.write_pos + 1) % self.capacity;
        true
    }

    /// Pop item
    pub fn pop(&mut self) -> Option<T> {
        if self.is_empty() {
            return None;
        }
        let item = self.data[self.read_pos].clone();
        self.read_pos = (self.read_pos + 1) % self.capacity;
        Some(item)
    }

    /// Is empty
    pub fn is_empty(&self) -> bool {
        self.write_pos == self.read_pos
    }

    /// Is full
    pub fn is_full(&self) -> bool {
        (self.write_pos + 1) % self.capacity == self.read_pos
    }

    /// Current size
    pub fn len(&self) -> usize {
        if self.write_pos >= self.read_pos {
            self.write_pos - self.read_pos
        } else {
            self.capacity - self.read_pos + self.write_pos
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ring_buffer() {
        let mut rb = RingBuffer::new(10, 0);
        rb.push(1);
        rb.push(2);
        assert_eq!(rb.pop(), Some(1));
        assert_eq!(rb.pop(), Some(2));
    }
}
