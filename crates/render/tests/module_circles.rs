//! Modules of this crate use each other from top to bottom only. The compiler allows circles
//! between modules, though not between crates, so this test looks for them.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};

/// Which other modules each module uses.
type Uses = BTreeMap<String, BTreeSet<String>>;

/// A file without comments, and without its tests: those may use whatever they need.
fn code(file: &str) -> String {
    let lines = file.lines().take_while(|line| *line != "#[cfg(test)]");
    let lines = lines.map(|line| line.split("//").next().unwrap_or_default());
    lines.collect::<Vec<_>>().join("\n")
}

/// The word that a text starts with. Empty if it starts with something else.
fn word(text: &str) -> &str {
    let end = text.find(|letter: char| !letter.is_alphanumeric() && letter != '_');
    &text[..end.unwrap_or(text.len())]
}

/// The names in `{a, b::{c, d}, e::f}` that are directly inside: `a`, `b` and `e`.
fn names_in(group: &str) -> Vec<&str> {
    let mut names = Vec::new();
    let mut depth = 0;
    for (at, letter) in group.char_indices() {
        match letter {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            break;
        }
        if depth == 1 && (letter == '{' || letter == ',') {
            names.push(word(group[at + 1..].trim_start()));
        }
    }
    names.retain(|name| !name.is_empty());
    names
}

/// Everything that follows `crate::`. No module has others inside, so `super` is the same.
fn names_from_crate(code: &str) -> Vec<String> {
    let code = code.replace("super::", "crate::");
    let after = code.split("crate::").skip(1);
    after
        .flat_map(|rest| {
            if rest.starts_with('{') {
                names_in(rest)
            } else {
                vec![word(rest)]
            }
        })
        .map(str::to_owned)
        .collect()
}

/// `lib` is the code of lib.rs, and `read` gives that of a module.
fn uses(lib: &str, read: impl Fn(&str) -> String) -> Uses {
    let statements = || lib.split(';').map(str::trim);
    let modules: BTreeSet<_> = statements()
        .filter_map(|it| it.strip_prefix("mod "))
        .collect();
    // Which module a name comes from that lib.rs passes on, as in `crate::LinearColor`.
    let mut homes = BTreeMap::new();
    for (module, names) in statements()
        .filter_map(|it| it.strip_prefix("pub use "))
        .filter_map(|it| it.split_once("::"))
    {
        let names = if names.starts_with('{') {
            names_in(names)
        } else {
            vec![word(names)]
        };
        homes.extend(names.into_iter().map(|name| (name, module)));
    }
    let used_by = |module: &str| {
        let names = names_from_crate(&code(&read(module)));
        let home = |name: &String| {
            let own = modules.get(name.as_str()).or(homes.get(name.as_str()));
            own.map(|home| (*home).to_owned())
        };
        names
            .iter()
            .filter_map(home)
            .filter(|home| home != module)
            .collect()
    };
    (modules.iter())
        .map(|module| ((*module).to_owned(), used_by(module)))
        .collect()
}

/// What is left after taking away, again and again, every module that uses no other one that
/// is still there: all circles, and what uses them.
fn in_circles(mut uses: Uses) -> Uses {
    loop {
        let left: BTreeSet<_> = uses.keys().cloned().collect();
        let before = uses.len();
        uses.retain(|_, used| !used.is_disjoint(&left));
        if uses.len() == before {
            return uses;
        }
    }
}

#[test]
fn no_modules_use_each_other_in_a_circle() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    let read = |module: &str| {
        let path = format!("{folder}/{module}.rs");
        fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
    };
    let uses = uses(&code(&read("lib")), read);
    // The search works: these are really there.
    assert!(uses.len() > 20, "only {} modules", uses.len());
    assert!(uses["scene"].contains("trees") && uses["trees"].contains("target"));
    let circles = in_circles(uses);
    assert!(
        circles.is_empty(),
        "move what these share into a module below them: {circles:#?}"
    );
}

#[test]
fn circles_are_found() {
    let lib = "mod a;\nmod b;\nmod c;\npub use a::{Low, other};\npub use b::High;";
    let of = |a: &str| {
        let files = [
            ("a", a),
            ("b", "use crate::{\n    c::{X, Y},\n    Low,\n};"),
            ("c", ""),
        ];
        let files = BTreeMap::from(files);
        in_circles(uses(lib, |module| files[module].to_owned()))
    };
    assert!(of("").is_empty());
    assert!(of("// crate::High\n#[cfg(test)]\nuse crate::b;").is_empty());
    // By its name, by one that lib.rs passes on, and as `super`.
    for a in [
        "use crate::b::High;",
        "fn f(_: crate::High) {}",
        "use super::{c, b};",
    ] {
        let found = of(a);
        assert!(found.keys().eq(["a", "b"]), "{a}: {found:?}");
    }
}
