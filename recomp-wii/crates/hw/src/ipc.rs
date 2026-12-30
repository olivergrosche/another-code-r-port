//! The IPC registers: how the game hands requests to the system software and learns of replies.
//!
//! The game writes a request's address to the message register and sets "execute". The system
//! software first acknowledges (flag Y2), then, once the request is done, publishes the request's
//! address back with "reply ready" (flag Y1). Each flag raises the IPC interrupt if enabled, and
//! the game clears each before the next is presented.

use crate::ios::Ios;
use wii_runtime::{Mem, clock};
use std::collections::VecDeque;

/// The least a disc read takes, in nanoseconds of guest time. (A console's drive takes longer.)
const READ_TIME: u64 = 1_000_000;

#[derive(Default)]
pub struct Ipc {
    pub ppc_msg: u32,
    pub arm_msg: u32,
    x1: bool,
    x2: bool,
    y1: bool,
    y2: bool,
    iy1: bool,
    iy2: bool,
    acks: VecDeque<u32>,
    replies: VecDeque<u32>,
    /// Disc reads that are done, and when the game is to learn of it (guest time).
    reading: VecDeque<(u64, u32)>,
    pub ios: Ios,
}

impl Ipc {
    pub fn ctrl(&self) -> u32 {
        (self.iy2 as u32) << 5
            | (self.iy1 as u32) << 4
            | (self.x2 as u32) << 3
            | (self.y1 as u32) << 2
            | (self.y2 as u32) << 1
            | self.x1 as u32
    }

    /// Handles a write to the control register. Returns true if it raises the IPC interrupt.
    pub fn write_ctrl(&mut self, value: u32, mem: Mem) -> bool {
        self.x1 = value & 1 != 0;
        self.x2 = value & 8 != 0;
        if value & 4 != 0 {
            self.y1 = false;
        }
        if value & 2 != 0 {
            self.y2 = false;
        }
        self.iy1 = value & 0x10 != 0;
        self.iy2 = value & 0x20 != 0;
        // Writing a flag bit raises the interrupt when its enable is set, even though the write
        // clears the flag; the game acknowledges the interrupt right after.
        let raise = (value & 4 != 0 && self.iy1) || (value & 2 != 0 && self.iy2);

        if self.x1 {
            let request = self.ppc_msg;
            self.acks.push_back(request);
            self.replies.extend(self.ios.execute(mem, request));
            let due = clock::now() + READ_TIME;
            self.reading.extend(self.ios.take_soon().into_iter().map(|request| (due, request)));
        }
        raise
    }

    /// When the next disc read is to be answered.
    pub fn next_read(&self) -> Option<u64> {
        self.reading.front().map(|read| read.0)
    }

    /// Hands on the replies of the disc reads that have taken their time by `now`.
    pub fn finish_reads(&mut self, now: u64) {
        while let Some((_, request)) = self.reading.pop_front_if(|read| read.0 <= now) {
            self.replies.push_back(request);
        }
    }

    /// Presents the next acknowledgement or reply if the game has consumed the previous one.
    /// `interrupt_pending` is whether the IPC interrupt flag is still set. Returns true if this
    /// raises the interrupt.
    pub fn pump(&mut self, interrupt_pending: bool) -> bool {
        if self.y1 || self.y2 || interrupt_pending {
            return false;
        }
        if self.acks.pop_front().is_some() {
            self.y2 = true;
            self.iy2
        } else if let Some(request) = self.replies.pop_front() {
            self.arm_msg = request;
            self.y1 = true;
            self.iy1
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disc_read_is_answered_after_its_time_and_not_before() {
        let mut ipc = Ipc::default();
        ipc.reading.extend([(100, 0x10), (200, 0x20)]);
        ipc.finish_reads(99);
        assert!(!ipc.pump(false) && !ipc.y1);
        ipc.finish_reads(100);
        ipc.pump(false);
        assert_eq!((ipc.y1, ipc.arm_msg, ipc.next_read()), (true, 0x10, Some(200)));
    }
}
