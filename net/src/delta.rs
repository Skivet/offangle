//! Sends only what changed since a version the other side already has.
//!
//! Both versions are laid out alike, so XOR turns everything unchanged into
//! zeros, and runs of zeros become short.

/// Writes `new` as its difference from `old`.
pub fn encode(old: &[u8], new: &[u8]) -> Vec<u8> {
    let differs = |i: usize| new[i] != old.get(i).copied().unwrap_or(0);
    let mut out = (new.len() as u32).to_le_bytes().to_vec();
    let mut at = 0;
    while at < new.len() {
        let same = (at..new.len())
            .take(255)
            .take_while(|&i| !differs(i))
            .count();
        at += same;
        let mut end = at;
        // A single unchanged byte is cheaper to repeat than to skip.
        while end < new.len() && end - at < 255 {
            if !differs(end) && (end + 1 >= new.len() || !differs(end + 1)) {
                break;
            }
            end += 1;
        }
        out.extend([same as u8, (end - at) as u8]);
        out.extend((at..end).map(|i| new[i] ^ old.get(i).copied().unwrap_or(0)));
        at = end;
    }
    out
}

/// The most a version may take up, so that nobody can fill the memory.
const MAX_SIZE: usize = 256 * 1024;

pub fn decode(old: &[u8], delta: &[u8]) -> Option<Vec<u8>> {
    let (size, mut rest) = delta.split_first_chunk::<4>()?;
    let size = u32::from_le_bytes(*size) as usize;
    if size > MAX_SIZE {
        return None;
    }
    let mut new = old.to_vec();
    new.resize(size, 0);
    let mut at = 0;
    while let [same, changed, more @ ..] = rest {
        at += *same as usize;
        let changed = *changed as usize;
        let bytes = more.get(..changed)?;
        for (byte, change) in new.get_mut(at..at + changed)?.iter_mut().zip(bytes) {
            *byte ^= change;
        }
        at += changed;
        rest = &more[changed..];
    }
    (rest.is_empty() && at == size).then_some(new)
}
