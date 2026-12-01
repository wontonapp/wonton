use super::{DevicePayload, MAX_BODY_CHARS, MAX_PLAINTEXT_BYTES};

impl DevicePayload {
    /// 把正文收进预算后序列化成发给设备的字节：换行合并成空格、最多 [`MAX_BODY_CHARS`] 个字符；还放不下时按
    /// 房间名 → 发送者显示名 → 正文 的顺序丢（ADR-0118 §2），`server`、`room_id`、`event_id`、`sender` 一定留着。
    pub fn encode(&mut self) -> Vec<u8> {
        self.fit_body();
        let mut encoded = self.to_bytes();
        for dropped in 0..2 {
            if encoded.len() <= MAX_PLAINTEXT_BYTES {
                return encoded;
            }
            match dropped {
                0 => self.room_name = None,
                _ => self.sender_display_name = None,
            }
            encoded = self.to_bytes();
        }
        if encoded.len() <= MAX_PLAINTEXT_BYTES {
            return encoded;
        }
        self.cut_body_to_fit(encoded)
    }

    /// 换行合并成空格，再截到 [`MAX_BODY_CHARS`] 个字符（按 UTF-8 字符边界切）。
    fn fit_body(&mut self) {
        let Some(body) = &self.body else { return };
        let flattened = body.replace(['\n', '\r'], " ");
        if flattened.chars().count() <= MAX_BODY_CHARS {
            self.body = Some(flattened);
            return;
        }
        self.body = Some(flattened.chars().take(MAX_BODY_CHARS).collect());
        self.truncated = true;
    }

    /// 正文还是太长：二分出放得下的最长前缀。整段都放不下时只留固定字段。
    fn cut_body_to_fit(&mut self, encoded: Vec<u8>) -> Vec<u8> {
        let Some(body) = self.body.clone() else {
            return encoded;
        };
        // 标记本身也占字节，量的时候就要算进去。
        self.truncated = true;
        let chars: Vec<char> = body.chars().collect();
        let (mut low, mut high) = (0, chars.len());
        let mut best = self.to_bytes();
        while low < high {
            let middle = (low + high).div_ceil(2);
            self.body = Some(chars[..middle].iter().collect());
            let candidate = self.to_bytes();
            if candidate.len() <= MAX_PLAINTEXT_BYTES {
                low = middle;
                best = candidate;
            } else {
                high = middle - 1;
            }
        }
        if low == 0 {
            self.body = None;
            return self.to_bytes();
        }
        best
    }

    fn to_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("a push payload always serializes")
    }
}
