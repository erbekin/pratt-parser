use std::{borrow::Cow, collections::HashMap, fmt::Display, rc::Rc};

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub struct ConstantId(usize);

impl Display for ConstantId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ConstID({})", self.0)
    }
}

pub struct ConstantTable {
    map : HashMap<Rc<str>, ConstantId>,
    constants: Vec<Rc<str>>,
}

impl ConstantTable {
    // create new constant table
    pub fn new() -> Self {
        Self { map: HashMap::new(), constants: Vec::new() }
    }
    //
    pub fn intern<'a>(&mut self, s : Cow<'a, str>) -> ConstantId {
        match self.map.get(s.as_ref()) {
            Some(id) => *id,
            None => {
                let id = ConstantId(self.constants.len());
                let rc : Rc<str> = Rc::from(s.to_owned());
                self.map.insert(rc.clone(), id);
                self.constants.push(rc);
                id
            }
        }
    }

    pub fn get(&self, s : ConstantId) -> Option<Rc<str>> {
        self.constants.get(s.0).cloned()
    }
    pub fn debug_print(&self) {
        for (i, v) in self.constants.iter().enumerate() {
            println!("ConstID {} = {} ", i, v);
        }
    }
}

impl Display for ConstantTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ConstantTable:")?;
        for s in &self.constants {
            write!(f, "{}, ", s.as_ref())?;
        }
        Ok(())
    }
}
