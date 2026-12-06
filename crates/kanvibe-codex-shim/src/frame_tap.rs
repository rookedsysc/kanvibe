//! 중계기가 그대로 전달하는 WebSocket 바이트에서 메시지 본문만 엿본다.
//!
//! 압축 확장을 협상하지 않으므로 프레임 본문은 평문이다. 클라이언트가 보낸 프레임은 마스크를 벗겨 읽고,
//! 제어 프레임은 무시하며, 조각난 메시지는 마지막 조각에서 합친다. 너무 큰 메시지는 읽지 않고 흘려보낸다.

const MAX_MESSAGE_BYTES: usize = 16 * 1024 * 1024;

const OPCODE_CONTINUATION: u8 = 0x0;
const OPCODE_TEXT: u8 = 0x1;
const OPCODE_BINARY: u8 = 0x2;

#[derive(Default)]
pub struct FrameTap {
    pending: Vec<u8>,
    message: Vec<u8>,
    is_collecting: bool,
    is_oversized: bool,
}

struct FrameHeader {
    is_final: bool,
    opcode: u8,
    mask: Option<[u8; 4]>,
    header_length: usize,
    payload_length: usize,
}

impl FrameTap {
    /// 전달한 바이트를 넣고, 이번에 끝난 메시지 본문들을 돌려준다
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<String> {
        self.pending.extend_from_slice(bytes);
        let mut messages = Vec::new();
        while let Some(header) = read_header(&self.pending) {
            let frame_length = header.header_length + header.payload_length;
            if self.pending.len() < frame_length {
                break;
            }
            let mut payload = self.pending[header.header_length..frame_length].to_vec();
            if let Some(mask) = header.mask {
                payload
                    .iter_mut()
                    .enumerate()
                    .for_each(|(index, byte)| *byte ^= mask[index % 4]);
            }
            self.pending.drain(..frame_length);
            if let Some(message) = self.collect(&header, payload) {
                messages.push(message);
            }
        }
        messages
    }

    fn collect(&mut self, header: &FrameHeader, payload: Vec<u8>) -> Option<String> {
        match header.opcode {
            OPCODE_TEXT | OPCODE_BINARY => {
                self.message = payload;
                self.is_collecting = true;
                self.is_oversized = false;
            }
            OPCODE_CONTINUATION if self.is_collecting => {
                if self.message.len() + payload.len() > MAX_MESSAGE_BYTES {
                    self.is_oversized = true;
                    self.message.clear();
                } else if !self.is_oversized {
                    self.message.extend_from_slice(&payload);
                }
            }
            _ => return None,
        }
        if !header.is_final {
            return None;
        }
        self.is_collecting = false;
        let message = std::mem::take(&mut self.message);
        (!self.is_oversized).then(|| String::from_utf8_lossy(&message).into_owned())
    }
}

fn read_header(bytes: &[u8]) -> Option<FrameHeader> {
    let first = *bytes.first()?;
    let second = *bytes.get(1)?;
    let is_masked = second & 0x80 != 0;
    let (payload_length, mut header_length) = match second & 0x7f {
        126 => (
            u16::from_be_bytes([*bytes.get(2)?, *bytes.get(3)?]) as usize,
            4,
        ),
        127 => {
            let extended: [u8; 8] = bytes.get(2..10)?.try_into().ok()?;
            (u64::from_be_bytes(extended) as usize, 10)
        }
        length => (length as usize, 2),
    };
    let mask = if is_masked {
        let key: [u8; 4] = bytes
            .get(header_length..header_length + 4)?
            .try_into()
            .ok()?;
        header_length += 4;
        Some(key)
    } else {
        None
    };
    Some(FrameHeader {
        is_final: first & 0x80 != 0,
        opcode: first & 0x0f,
        mask,
        header_length,
        payload_length,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(opcode: u8, is_final: bool, payload: &[u8], mask: Option<[u8; 4]>) -> Vec<u8> {
        let mut bytes = vec![(if is_final { 0x80 } else { 0 }) | opcode];
        let mask_bit = if mask.is_some() { 0x80 } else { 0 };
        match payload.len() {
            length if length < 126 => bytes.push(mask_bit | length as u8),
            length if length <= u16::MAX as usize => {
                bytes.push(mask_bit | 126);
                bytes.extend_from_slice(&(length as u16).to_be_bytes());
            }
            length => {
                bytes.push(mask_bit | 127);
                bytes.extend_from_slice(&(length as u64).to_be_bytes());
            }
        }
        match mask {
            Some(key) => {
                bytes.extend_from_slice(&key);
                bytes.extend(
                    payload
                        .iter()
                        .enumerate()
                        .map(|(index, byte)| byte ^ key[index % 4]),
                );
            }
            None => bytes.extend_from_slice(payload),
        }
        bytes
    }

    #[test]
    fn masked_and_fragmented_messages_split_across_reads_come_out_whole() {
        let long = "x".repeat(70_000);
        let mut stream = frame(OPCODE_TEXT, true, b"{\"id\":1}", Some([1, 2, 3, 4]));
        stream.extend(frame(0x9, true, b"ping", None));
        stream.extend(frame(OPCODE_TEXT, false, b"{\"a\":", None));
        stream.extend(frame(OPCODE_CONTINUATION, true, b"2}", None));
        stream.extend(frame(OPCODE_TEXT, true, long.as_bytes(), None));
        let mut tap = FrameTap::default();

        let mut messages = Vec::new();
        for chunk in stream.chunks(7) {
            messages.extend(tap.feed(chunk));
        }

        assert_eq!(
            messages,
            vec!["{\"id\":1}".to_string(), "{\"a\":2}".to_string(), long]
        );
    }
}
