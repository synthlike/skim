//! Follow Solidity's two-word mapping preimages within one basic block.
use scent::stack::{Stack, Value};

#[derive(Clone, Copy)]
struct Key {
    base: [u8; 32],
    depth: usize,
}

#[derive(Default)]
pub(crate) struct Tracker {
    // Mirror only derived keys. Constants come from scent's pre-instruction stack.
    keys: Vec<Option<Key>>,
    wrote_key: bool,
    base: Option<Key>,
}

impl Tracker {
    fn peek(&self, depth: usize) -> Option<Key> {
        self.keys.iter().rev().nth(depth).copied().flatten()
    }

    fn pop(&mut self, n: usize) {
        self.keys.truncate(self.keys.len().saturating_sub(n));
    }

    fn store(&mut self, stack: &Stack) {
        match stack.peek(0).as_usize() {
            Some(0) => self.wrote_key = true,
            Some(32) => {
                self.base = self.peek(1).or_else(|| match stack.peek(1) {
                    Value::Constant(base) => Some(Key { base, depth: 0 }),
                    _ => None,
                })
            }
            Some(64..) => (),
            _ => {
                self.wrote_key = false;
                self.base = None;
            }
        }
    }

    pub(crate) fn step(&mut self, op: u8, stack: &Stack) -> Option<String> {
        let mut access = None;
        match op {
            0x5f..=0x7f
            | 0x30
            | 0x32..=0x34
            | 0x36
            | 0x38
            | 0x3a
            | 0x3d
            | 0x41..=0x48
            | 0x4a
            | 0x58..=0x5a => self.keys.push(None),
            0x80..=0x8f => self.keys.push(self.peek((op - 0x80) as usize)),
            0x90..=0x9f => {
                let depth = (op - 0x8f) as usize;
                if self.keys.len() <= depth {
                    let missing = depth + 1 - self.keys.len();
                    self.keys.resize(depth + 1, None);
                    self.keys.rotate_right(missing);
                }
                let top = self.keys.len() - 1;
                self.keys.swap(top, top - depth);
            }
            0x50 => self.pop(1),
            0x52 => {
                self.store(stack);
                self.pop(2);
            }
            0x20 => {
                let mapping = self.wrote_key
                    && stack.peek(0).as_usize() == Some(0)
                    && stack.peek(1).as_usize() == Some(64);
                let key = self.base.filter(|_| mapping).map(|k| Key {
                    depth: k.depth + 1,
                    ..k
                });
                self.pop(2);
                self.keys.push(key);
            }
            0x54 | 0x55 => {
                if let Some(key) = self.peek(0) {
                    access = Some(format!(
                        "map[{}]{}",
                        crate::slot(Value::Constant(key.base)),
                        "[*]".repeat(key.depth - 1)
                    ));
                }
                if op == 0x54 {
                    self.pop(1);
                    self.keys.push(None);
                } else {
                    self.pop(2);
                }
            }
            0x15 | 0x19 | 0x31 | 0x35 | 0x3b | 0x3f | 0x40 | 0x49 | 0x51 | 0x5c => {
                self.pop(1);
                self.keys.push(None);
            }
            0x01..=0x07 | 0x0a..=0x0b | 0x10..=0x14 | 0x16..=0x18 | 0x1a..=0x1d => {
                let key = match op {
                    0x01 if stack.peek(0).as_usize() == Some(0) => self.peek(1),
                    0x01 if stack.peek(1).as_usize() == Some(0) => self.peek(0),
                    _ => None,
                };
                self.pop(2);
                self.keys.push(key);
            }
            // JUMPDEST, control transfers and unmodeled memory effects invalidate facts.
            _ => *self = Self::default(),
        }
        access
    }
}
