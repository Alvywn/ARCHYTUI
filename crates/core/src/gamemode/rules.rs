pub const MAX_RULES: usize = 32;
pub const CLASS_LIMIT: usize = 255;
pub const TITLE_LIMIT: usize = 128;
pub const FILE_LIMIT: usize = 64 * 1024;

fn cleaned(text: &str, limit: usize) -> Option<String> {
    if text.chars().count() > limit {
        return None;
    }
    let value:String=text.chars().filter(|c|!c.is_control() && !matches!(c,'\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}')).collect();
    Some(value.trim().to_owned())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    class: String,
    title: String,
}
impl Rule {
    pub fn new(class: &str, title: &str) -> Option<Self> {
        let class = cleaned(class, CLASS_LIMIT)?;
        let fragment = cleaned(title, TITLE_LIMIT)?;
        if class.is_empty() || (!title.is_empty() && fragment.is_empty()) {
            return None;
        }
        Some(Self {
            class,
            title: fragment,
        })
    }
    pub fn class(&self) -> &str {
        &self.class
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn matches(&self, class: &str, title: &str, own_window: bool) -> bool {
        !own_window && self.class == class && title.contains(&self.title)
    }
}

#[derive(Clone, Default)]
pub struct Rules(Vec<Rule>);
impl Rules {
    pub fn items(&self) -> &[Rule] {
        &self.0
    }
    pub fn add(&mut self, r: Rule) -> bool {
        if self.0.len() >= MAX_RULES || self.0.contains(&r) {
            return false;
        }
        self.0.push(r);
        true
    }
    pub fn remove(&mut self, r: &Rule) -> bool {
        let Some(i) = self.0.iter().position(|item| item == r) else {
            return false;
        };
        self.0.remove(i);
        true
    }
    pub fn encode(&self) -> String {
        let mut s = String::from("format=1\n");
        for r in &self.0 {
            s.push_str(&r.class);
            s.push('\t');
            s.push_str(&r.title);
            s.push('\n');
        }
        s
    }
    pub fn decode(s: &str) -> Option<Self> {
        if s.len() > FILE_LIMIT {
            return None;
        }
        let mut lines = s.lines();
        if lines.next() != Some("format=1") {
            return None;
        }
        let mut rules = Self::default();
        for line in lines {
            let (class, title) = line.split_once('\t')?;
            if title.contains('\t') || !rules.add(Rule::new(class, title)?) {
                return None;
            }
        }
        Some(rules)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_class_optional_substring_and_own_windows() {
        assert!(Rule::new("", "").is_none());
        let r = Rule::new("Game", "猫").unwrap();
        assert!(r.matches("Game", "猫 - Round 2", false));
        assert!(!r.matches("Game2", "猫", false));
        assert!(!r.matches("Game", "Round 2", false));
        assert!(!r.matches("Game", "猫", true));
        assert!(Rule::new("Game", "")
            .unwrap()
            .matches("Game", "changed", false));
    }
    #[test]
    fn limits_controls_and_rtl_round_trip() {
        let r = Rule::new("محرك", "猫\u{202e}\nلعبة").unwrap();
        assert_eq!(r.title(), "猫لعبة");
        assert!(Rule::new("a", "\u{202e}").is_none());
        assert!(Rule::new(&"a".repeat(CLASS_LIMIT + 1), "").is_none());
        assert!(Rule::new("a", &"a".repeat(TITLE_LIMIT + 1)).is_none());
        let mut rules = Rules::default();
        assert!(rules.add(r.clone()));
        assert!(!rules.add(r));
        for n in 1..MAX_RULES {
            assert!(rules.add(Rule::new(&n.to_string(), "").unwrap()));
        }
        assert!(!rules.add(Rule::new("overflow", "").unwrap()));
        assert_eq!(
            Rules::decode(&rules.encode()).unwrap().items(),
            rules.items()
        );
        assert!(Rules::decode("format=1\na\tb\tc").is_none());
    }
}
