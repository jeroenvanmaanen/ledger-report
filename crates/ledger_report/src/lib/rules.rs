use std::{
    fmt::{Debug, Display},
    sync::{LazyLock, RwLock},
};

use log::trace;
use serde::Serialize;

use crate::{details::Details, errors::ReportError, prepare::Entry};

use self::Treatment::*;

static RULES: RwLock<LazyLock<Rules>> = RwLock::new(LazyLock::new(|| Rules {
    rules: vec![
        Rule {
            jar: b(StringEqual("S".to_owned())),
            contra_account: b(All),
            remarks: b(StringContains("vakantie".to_owned())),
            treatment: Annotate {
                label: "vakantie".to_owned(),
            },
        },
        Rule {
            jar: b(StringEqual("E".to_owned())),
            contra_account: b(StringEqual("NL57RABO0345772989 ".to_owned())),
            remarks: b(All),
            treatment: Annotate {
                label: "zangles".to_owned(),
            },
        },
        Rule {
            jar: b(StringEqual("E".to_owned())),
            contra_account: b(All),
            remarks: b(StringPrefix("NL57RABO0345772989 ".to_owned())),
            treatment: Annotate {
                label: "zangles".to_owned(),
            },
        },
        Rule {
            jar: b(All),
            contra_account: b(StringEqual("NL57RABO0345772989 ".to_owned())),
            remarks: b(All),
            treatment: WrongJar {
                expected_jar: "E".to_owned(),
            },
        },
        Rule {
            jar: b(All),
            contra_account: b(All),
            remarks: b(StringPrefix("NL57RABO0345772989 ".to_owned())),
            treatment: WrongJar {
                expected_jar: "E".to_owned(),
            },
        },
    ],
}));

type BoxedTest<T> = Box<dyn Test<T> + Send + Sync>;

fn b<I: ?Sized, T: Test<I> + Send + Sync + 'static>(t: T) -> BoxedTest<I> {
    Box::new(t)
}

struct Rules {
    rules: Vec<Rule>,
}

struct Rule {
    jar: BoxedTest<str>,
    contra_account: BoxedTest<str>,
    remarks: BoxedTest<str>,
    treatment: Treatment,
}

trait Test<T: ?Sized>: Send + Debug {
    fn apply(&self, v: &T) -> bool;
}

// #[derive(Debug)]
// struct Equal<T: Eq>(T);
//
// impl<T: Eq + Send + Debug> Test<T> for Equal<T> {
//     fn apply(&self, v: &T) -> bool {
//         *v == self.0
//     }
// }

#[derive(Debug)]
struct StringEqual(String);

impl<'a> Test<str> for StringEqual {
    fn apply(&self, v: &str) -> bool {
        v == self.0
    }
}

#[derive(Debug)]
struct StringPrefix(String);

impl<'a> Test<str> for StringPrefix {
    fn apply(&self, v: &str) -> bool {
        v.starts_with(&self.0)
    }
}

#[derive(Debug)]
struct StringContains(String);

impl<'a> Test<str> for StringContains {
    fn apply(&self, v: &str) -> bool {
        v.to_lowercase().contains(&self.0.to_ascii_lowercase())
    }
}

#[derive(Debug)]
struct All;

impl<T: ?Sized + Debug> Test<T> for All {
    fn apply(&self, v: &T) -> bool {
        trace!("Apply 'All' to {:?}", v);
        true
    }
}

#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Treatment {
    Annotate {
        label: String,
    },

    WrongJar {
        #[serde(rename = "expectedJar")]
        expected_jar: String,
    },

    #[default]
    Other,
}

impl Display for Treatment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Annotate { label } => f.write_str(label),
            WrongJar { expected_jar } => f.write_fmt(format_args!("--> {expected_jar}")),
            Other => f.write_str("-"),
        }
    }
}

impl Rule {
    fn apply(&self, details: &Details) -> Option<Treatment> {
        let compound = details.compound();
        let intended_jar = compound.intended_jar().as_deref().unwrap_or("?");
        if !self.jar.apply(intended_jar) {
            trace!("Test failed: jar: {:?}: {:?}", self.jar, intended_jar);
            return None;
        }
        for member in compound.members().values() {
            if let Some(entry) = details.entries().get(member.id()) {
                if self.apply_tests(entry).is_some() {
                    return Some(self.treatment.clone());
                }
            }
        }
        None
    }
    fn apply_tests(&self, entry: &Entry) -> Option<()> {
        apply_test("contra acc", &self.contra_account, entry.contra_account())?;
        apply_test("remarks", &self.remarks, entry.remarks())?;
        Some(())
    }
}

pub fn apply_rules(details: &Details) -> Result<Treatment, ReportError> {
    if let Ok(rules) = RULES.read() {
        for rule in &rules.rules {
            if let Some(treatment) = rule.apply(details) {
                return Ok(treatment);
            }
        }
    }
    Ok(Other)
}

fn apply_test<T: ?Sized + Debug>(label: &str, test: &BoxedTest<T>, value: &T) -> Option<()> {
    let result = test.apply(value);
    if !result {
        trace!("Test failed: {label}: {test:?}: {value:?}");
    }
    Some(result).filter(|r| *r).map(|_| ())
}
