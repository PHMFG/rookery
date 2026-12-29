use std::process::Command;

const MEGA: f64 = 1024.0 * 1024.0;
const SMALLEST_PART: f64 = 2.0;

pub(crate) struct Memory {
    now: f64,
    peak: f64,
    parts: Vec<(String, f64)>,
}

impl Memory {
    pub fn read() -> Option<Self> {
        let output = Command::new("/usr/bin/footprint")
            .args(["--format", "bytes", &std::process::id().to_string()])
            .output()
            .ok()?;
        Self::parse(&String::from_utf8_lossy(&output.stdout))
    }

    fn parse(text: &str) -> Option<Self> {
        Some(Self {
            now: field(text, "phys_footprint:")?,
            peak: field(text, "phys_footprint_peak:")?,
            parts: text.lines().filter_map(part).collect(),
        })
    }

    pub fn report(&self, name: &str, thumbnails: usize) -> Vec<String> {
        let (now, peak) = (self.now, self.peak);
        let mut lines = vec![format!(
            "{name}: {now:.1} MB, peak {peak:.1} MB, {thumbnails} thumbnails open"
        )];
        let parts = self.parts.iter();
        lines.extend(parts.map(|(part, size)| format!("    {size:>5.1} MB  {part}")));
        lines
    }
}

fn field(text: &str, name: &str) -> Option<f64> {
    let (_, rest) = text.split_once(name)?;
    let bytes: f64 = rest.split_whitespace().next()?.parse().ok()?;
    Some(bytes / MEGA)
}

fn part(line: &str) -> Option<(String, f64)> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [dirty, "B", _, "B", _, "B", _, name @ ..] = words.as_slice() else {
        return None;
    };
    let size = dirty.parse::<f64>().ok()? / MEGA;
    (size >= SMALLEST_PART).then(|| (name.join(" "), size))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSWER: &str = "
        Dirty Clean Reclaimable Regions Category
        33554432 B  0 B  0 B  21  IOSurface
        4096 B  0 B  0 B  1  Foundation
        phys_footprint: 104857600 B
        phys_footprint_peak: 157286400 B
    ";

    #[test]
    fn small_category_stays_out_of_the_report() {
        let memory = Memory::parse(ANSWER).unwrap();
        assert_eq!(
            memory.report("idle", 38),
            [
                "idle: 100.0 MB, peak 150.0 MB, 38 thumbnails open",
                "     32.0 MB  IOSurface",
            ]
        );
    }

    #[test]
    fn an_answer_without_the_total_is_no_answer() {
        assert!(Memory::parse("footprint: no such process").is_none());
    }
}
