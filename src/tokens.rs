use std::fmt;

#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub struct Tokens(pub usize);

impl Tokens {
    pub const fn and(self, more: Tokens) -> Tokens {
        Tokens(self.0 + more.0)
    }
}

impl fmt::Display for Tokens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} tokens", self.0)
    }
}

#[derive(Clone, Copy)]
pub struct Place(pub usize);

impl Place {
    pub const fn after(tokens: Tokens) -> Place {
        Place(tokens.0)
    }

    pub const fn further_by(self, tokens: Tokens) -> Place {
        Place(self.0 + tokens.0)
    }

    pub const fn is_within(self, tokens: Tokens) -> bool {
        self.0 < tokens.0
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "token {}", self.0)
    }
}

#[derive(Clone, Copy)]
pub struct Percent(pub u8);
