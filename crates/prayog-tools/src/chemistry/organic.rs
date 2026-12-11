//! Organic chemistry for `chem_isomer`, `chem_mechanism` and `chem_functional`: molecular graphs of acyclic organic molecules
//! (a small SMILES reader, with `/` and `\` double-bond marks), constitutional isomer enumeration (CnH2n+2 and CnH2n+2O), IUPAC names
//! (longest chain, lowest locants, alphabetical prefixes), chiral centres with CIP priorities and R/S, E/Z and cis/trans, the
//! Markovnikov product, conformer energies, and the data of the functional groups and homologous series. Pure functions.
use std::collections::BTreeSet;

pub type V3 = [f64; 3];

#[derive(Debug, Clone)]
pub struct G {
    pub el: Vec<String>,
    /// `(i, j, order)` with `i` parsed before `j`.
    pub bonds: Vec<(usize, usize, u8)>,
    /// `/` = +1, `\` = -1, 0 none; read from the earlier to the later atom of the bond.
    pub dir: Vec<i8>,
}

pub fn valence(el: &str) -> usize {
    match el {
        "C" => 4,
        "N" => 3,
        "O" => 2,
        _ => 1,
    }
}

pub fn atomic_number(el: &str) -> u8 {
    match el {
        "H" => 1,
        "C" => 6,
        "N" => 7,
        "O" => 8,
        "F" => 9,
        "Cl" => 17,
        "Br" => 35,
        "I" => 53,
        _ => 0,
    }
}

impl G {
    pub fn nb(&self, i: usize) -> Vec<(usize, u8)> {
        self.bonds.iter().filter_map(|&(a, b, o)| if a == i { Some((b, o)) } else if b == i { Some((a, o)) } else { None }).collect()
    }
    pub fn deg(&self, i: usize) -> usize {
        self.nb(i).len()
    }
    pub fn bond_sum(&self, i: usize) -> usize {
        self.nb(i).iter().map(|x| x.1 as usize).sum()
    }
    pub fn h(&self, i: usize) -> usize {
        valence(&self.el[i]).saturating_sub(self.bond_sum(i))
    }
    pub fn n(&self) -> usize {
        self.el.len()
    }
    pub fn order(&self, a: usize, b: usize) -> u8 {
        self.bonds.iter().find(|x| (x.0 == a && x.1 == b) || (x.0 == b && x.1 == a)).map(|x| x.2).unwrap_or(0)
    }
    /// Molecular formula `C4H10O` (Hill order).
    pub fn formula(&self) -> String {
        let mut c = std::collections::BTreeMap::new();
        for i in 0..self.n() {
            *c.entry(self.el[i].clone()).or_insert(0usize) += 1;
            *c.entry("H".to_string()).or_insert(0) += self.h(i);
        }
        let mut s = String::new();
        let mut put = |k: &str, v: usize| {
            s.push_str(k);
            if v > 1 {
                s.push_str(&v.to_string());
            }
        };
        for k in ["C", "H"] {
            if let Some(&v) = c.get(k) {
                put(k, v);
            }
        }
        for (k, &v) in &c {
            if k != "C" && k != "H" {
                put(k, v);
            }
        }
        s
    }
}

/// Parse an acyclic SMILES string of C, N, O, F, Cl, Br, I with branches, `=`, `#`, `/` and `\`.
pub fn parse(s: &str) -> Result<G, String> {
    let ch: Vec<char> = s.trim().chars().collect();
    let mut g = G { el: vec![], bonds: vec![], dir: vec![] };
    let (mut stack, mut prev): (Vec<usize>, Option<usize>) = (vec![], None);
    let (mut order, mut dir) = (1u8, 0i8);
    let mut i = 0;
    while i < ch.len() {
        let c = ch[i];
        match c {
            '(' => {
                stack.push(prev.ok_or("a branch needs an atom before it")?);
            }
            ')' => {
                prev = Some(stack.pop().ok_or("unbalanced `)`")?);
            }
            '=' => order = 2,
            '#' => order = 3,
            '/' => dir = 1,
            '\\' => dir = -1,
            'C' | 'N' | 'O' | 'F' | 'I' | 'B' => {
                let el = if c == 'C' && ch.get(i + 1) == Some(&'l') {
                    i += 1;
                    "Cl".to_string()
                } else if c == 'B' && ch.get(i + 1) == Some(&'r') {
                    i += 1;
                    "Br".to_string()
                } else if c == 'B' {
                    return Err("unknown atom `B`".into());
                } else {
                    c.to_string()
                };
                g.el.push(el);
                let k = g.el.len() - 1;
                if let Some(p) = prev {
                    g.bonds.push((p, k, order));
                    g.dir.push(dir);
                }
                prev = Some(k);
                order = 1;
                dir = 0;
            }
            c if c.is_whitespace() => {}
            c => return Err(format!("unsupported SMILES character `{c}` (acyclic C, N, O, F, Cl, Br, I with branches, = # / \\)")),
        }
        i += 1;
    }
    if !stack.is_empty() {
        return Err("unbalanced `(`".into());
    }
    if g.el.is_empty() {
        return Err("empty SMILES".into());
    }
    for k in 0..g.n() {
        if g.bond_sum(k) > valence(&g.el[k]) {
            return Err(format!("atom {} ({}) has too many bonds", k, g.el[k]));
        }
    }
    Ok(g)
}

// ------------------------------------------------------------------ canonical strings and isomers

/// Canonical string of the branch at `v` hanging from `parent` (element, hydrogens, bond order, sorted children).
fn canon_rooted(g: &G, v: usize, parent: usize) -> String {
    let mut ch: Vec<String> = g.nb(v).iter().filter(|x| x.0 != parent).map(|&(w, o)| format!("{o}{}", canon_rooted(g, w, v))).collect();
    ch.sort();
    format!("{}{}({})", g.el[v], g.h(v), ch.concat())
}

/// Canonical string of the whole tree (the smallest rooted string over all roots).
pub fn canon(g: &G) -> String {
    (0..g.n()).map(|r| canon_rooted(g, r, usize::MAX)).min().unwrap_or_default()
}

fn grow(g: &G, el: &str, at: usize) -> G {
    let mut h = g.clone();
    h.el.push(el.into());
    h.bonds.push((at, h.el.len() - 1, 1));
    h.dir.push(0);
    h
}

/// All alkane skeletons with `n` carbons (constitutional isomers of CnH2n+2).
pub fn alkanes(n: usize) -> Vec<G> {
    let mut cur = vec![G { el: vec!["C".into()], bonds: vec![], dir: vec![] }];
    for _ in 1..n {
        let mut seen = BTreeSet::new();
        let mut next = vec![];
        for g in &cur {
            for at in 0..g.n() {
                if g.h(at) > 0 {
                    let h = grow(g, "C", at);
                    if seen.insert(canon(&h)) {
                        next.push(h);
                    }
                }
            }
        }
        cur = next;
    }
    cur
}

/// One isomer of a formula.
#[derive(Debug, Clone)]
pub struct Iso {
    pub g: G,
    pub name: String,
    /// `alkane`, `alcohol` or `ether`.
    pub class: &'static str,
    /// Heavy atoms of the longest chain (for layout).
    pub longest: usize,
}

/// Parse `C4H10`, `C3H8O`: `(carbons, hydrogens, oxygens)`.
pub fn parse_formula(f: &str) -> Result<(usize, usize, usize), String> {
    let ch: Vec<char> = f.trim().chars().collect();
    let (mut c, mut h, mut o) = (0, 0, 0);
    let mut i = 0;
    while i < ch.len() {
        let el = ch[i];
        i += 1;
        let mut num = String::new();
        while i < ch.len() && ch[i].is_ascii_digit() {
            num.push(ch[i]);
            i += 1;
        }
        let k: usize = if num.is_empty() { 1 } else { num.parse().map_err(|_| "bad count")? };
        match el {
            'C' => c += k,
            'H' => h += k,
            'O' => o += k,
            _ => return Err(format!("formula `{f}`: only C, H and O (CnH2n+2 or CnH2n+2O)")),
        }
    }
    Ok((c, h, o))
}

/// Constitutional isomers of CnH2n+2 (alkanes) and CnH2n+2O (alcohols and ethers), named, in textbook order.
pub fn isomers(formula: &str) -> Result<Vec<Iso>, String> {
    let (c, h, o) = parse_formula(formula)?;
    if c == 0 || c > 8 {
        return Err(format!("`{formula}`: 1 to 8 carbons"));
    }
    if h != 2 * c + 2 || o > 1 {
        return Err(format!("`{formula}`: formulas of the form CnH2n+2 (alkanes) or CnH2n+2O (alcohols and ethers) only"));
    }
    let mut out: Vec<Iso> = vec![];
    let mut seen = BTreeSet::new();
    for a in alkanes(c) {
        if o == 0 {
            out.push(mk_iso(a, "alkane"));
            continue;
        }
        for at in 0..a.n() {
            if a.h(at) > 0 {
                let m = grow(&a, "O", at);
                if seen.insert(canon(&m)) {
                    out.push(mk_iso(m, "alcohol"));
                }
            }
        }
        for k in 0..a.bonds.len() {
            let mut m = a.clone();
            let (x, y, _) = m.bonds[k];
            m.el.push("O".into());
            let ox = m.el.len() - 1;
            m.bonds[k] = (x, ox, 1);
            m.bonds.push((ox, y, 1));
            m.dir.push(0);
            if seen.insert(canon(&m)) {
                out.push(mk_iso(m, "ether"));
            }
        }
    }
    out.sort_by_key(|a| (a.class == "ether", std::cmp::Reverse(a.longest), a.name.clone()));
    Ok(out)
}

fn mk_iso(g: G, class: &'static str) -> Iso {
    let name = iupac(&g).map(|n| n.name).unwrap_or_default();
    let longest = longest_path(&g).len();
    Iso { g, name, class, longest }
}

/// How the isomer differs from the first of the list: `chain`, `position` or `functional group`.
pub fn relation(first: &Iso, other: &Iso) -> &'static str {
    if first.class != other.class {
        "functional-group isomer"
    } else if skeleton(&first.g) == skeleton(&other.g) {
        "position isomer"
    } else {
        "chain isomer"
    }
}

/// The carbon skeleton (the graph without O) as a canonical string.
fn skeleton(g: &G) -> String {
    let keep: Vec<usize> = (0..g.n()).filter(|&i| g.el[i] == "C").collect();
    let idx = |i: usize| keep.iter().position(|&k| k == i);
    let mut s = G { el: keep.iter().map(|_| "C".to_string()).collect(), bonds: vec![], dir: vec![] };
    for &(a, b, o) in &g.bonds {
        if let (Some(x), Some(y)) = (idx(a), idx(b)) {
            s.bonds.push((x, y, o));
            s.dir.push(0);
        }
    }
    // a skeleton with a cut (ether) is not a tree: compare the sorted component strings
    let mut comps: Vec<String> = vec![];
    let mut seen = vec![false; s.n()];
    for st in 0..s.n() {
        if seen[st] {
            continue;
        }
        let mut stack = vec![st];
        seen[st] = true;
        let mut mem = vec![];
        while let Some(x) = stack.pop() {
            mem.push(x);
            for (y, _) in s.nb(x) {
                if !seen[y] {
                    seen[y] = true;
                    stack.push(y);
                }
            }
        }
        let sub = induced(&s, &mem);
        comps.push(canon(&sub));
    }
    comps.sort();
    comps.join("|")
}

fn induced(g: &G, mem: &[usize]) -> G {
    let idx = |i: usize| mem.iter().position(|&k| k == i);
    let mut s = G { el: mem.iter().map(|&i| g.el[i].clone()).collect(), bonds: vec![], dir: vec![] };
    for &(a, b, o) in &g.bonds {
        if let (Some(x), Some(y)) = (idx(a), idx(b)) {
            s.bonds.push((x, y, o));
            s.dir.push(0);
        }
    }
    s
}

fn bfs_far(g: &G, s: usize) -> (usize, Vec<usize>) {
    let mut par = vec![usize::MAX; g.n()];
    let mut dist = vec![usize::MAX; g.n()];
    dist[s] = 0;
    let mut q = std::collections::VecDeque::from([s]);
    let mut last = s;
    while let Some(x) = q.pop_front() {
        last = x;
        for (y, _) in g.nb(x) {
            if dist[y] == usize::MAX {
                dist[y] = dist[x] + 1;
                par[y] = x;
                q.push_back(y);
            }
        }
    }
    (last, par)
}

/// The longest path through the heavy atoms of a connected tree (for the layout), as atom indices.
pub fn longest_path(g: &G) -> Vec<usize> {
    let (a, _) = bfs_far(g, 0);
    let (b, par) = bfs_far(g, a);
    let mut p = vec![b];
    while *p.last().unwrap() != a {
        let l = *p.last().unwrap();
        p.push(par[l]);
    }
    p.reverse();
    p
}

// ------------------------------------------------------------------ IUPAC names

fn stem(n: usize) -> &'static str {
    ["", "meth", "eth", "prop", "but", "pent", "hex", "hept", "oct", "non", "dec", "undec", "dodec"][n.min(12)]
}

fn mult(k: usize) -> &'static str {
    ["", "", "di", "tri", "tetra", "penta", "hexa"][k.min(6)]
}

fn mult_bis(k: usize) -> &'static str {
    ["", "", "bis", "tris", "tetrakis"][k.min(4)]
}

fn halo(el: &str) -> Option<&'static str> {
    match el {
        "F" => Some("fluoro"),
        "Cl" => Some("chloro"),
        "Br" => Some("bromo"),
        "I" => Some("iodo"),
        _ => None,
    }
}

/// The result of naming a molecule.
#[derive(Debug, Clone)]
pub struct Named {
    pub name: String,
    /// `pentane`, `but-1-ene`, `propan-2-ol`.
    pub parent: String,
    /// Atoms of the parent chain in numbering order.
    pub chain: Vec<usize>,
    /// `(locant, prefix name)` in alphabetical order of the prefixes.
    pub subs: Vec<(usize, String)>,
    pub oh: Vec<usize>,
    pub unsat: Vec<(usize, u8)>,
}

struct Cand {
    chain: Vec<usize>,
    oh: Vec<usize>,
    unsat: Vec<(usize, u8)>,
    subs: Vec<(usize, String, bool)>,
}

fn is_oh(g: &G, o: usize) -> bool {
    g.el[o] == "O" && g.deg(o) == 1
}

fn cpath(g: &G, a: usize, b: usize) -> Option<Vec<usize>> {
    let mut par = vec![usize::MAX; g.n()];
    let mut seen = vec![false; g.n()];
    seen[a] = true;
    let mut q = std::collections::VecDeque::from([a]);
    while let Some(x) = q.pop_front() {
        for (y, _) in g.nb(x) {
            if !seen[y] && g.el[y] == "C" {
                seen[y] = true;
                par[y] = x;
                q.push_back(y);
            }
        }
    }
    if !seen[b] {
        return None;
    }
    let mut p = vec![b];
    while *p.last().unwrap() != a {
        let l = *p.last().unwrap();
        p.push(par[l]);
    }
    p.reverse();
    Some(p)
}

/// Substituent names on a chain (locant = position + 1); `suffix_oh` makes OH on the chain a suffix instead of "hydroxy".
fn chain_subs(g: &G, chain: &[usize], suffix_oh: bool) -> (Vec<usize>, Vec<(usize, String, bool)>) {
    let (mut oh, mut subs) = (vec![], vec![]);
    for (i, &c) in chain.iter().enumerate() {
        for (w, o) in g.nb(c) {
            if chain.contains(&w) {
                continue;
            }
            let el = g.el[w].as_str();
            if let Some(h) = halo(el) {
                subs.push((i + 1, h.to_string(), false));
            } else if is_oh(g, w) {
                if suffix_oh {
                    oh.push(i + 1);
                } else {
                    subs.push((i + 1, "hydroxy".to_string(), false));
                }
            } else if el == "N" && g.deg(w) == 1 {
                subs.push((i + 1, "amino".to_string(), false));
            } else if el == "O" && g.deg(w) == 2 {
                let other = g.nb(w).iter().find(|x| x.0 != c).map(|x| x.0);
                if let Some(oc) = other {
                    let a = alkyl(g, oc, w);
                    let base = a.strip_suffix("yl").unwrap_or(&a).to_string();
                    let nm = format!("{base}oxy");
                    let cx = nm.contains(|ch: char| ch.is_ascii_digit());
                    subs.push((i + 1, nm, cx));
                }
            } else if el == "C" {
                let a = alkyl(g, w, c);
                let cx = a.contains(|ch: char| ch.is_ascii_digit());
                let _ = o;
                subs.push((i + 1, a, cx));
            }
        }
    }
    (oh, subs)
}

fn unsat_of(g: &G, chain: &[usize]) -> Vec<(usize, u8)> {
    (0..chain.len().saturating_sub(1)).filter_map(|i| {
        let o = g.order(chain[i], chain[i + 1]);
        if o > 1 {
            Some((i + 1, o))
        } else {
            None
        }
    }).collect()
}

fn alpha_key(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphabetic()).collect::<String>().to_lowercase()
}

fn orient_key(c: &Cand) -> (Vec<usize>, Vec<usize>, Vec<usize>, Vec<usize>) {
    let mut sl: Vec<usize> = c.subs.iter().map(|s| s.0).collect();
    sl.sort();
    let mut al: Vec<(String, usize)> = c.subs.iter().map(|s| (alpha_key(&s.1), s.0)).collect();
    al.sort();
    (c.oh.clone(), c.unsat.iter().map(|u| u.0).collect(), sl, al.iter().map(|a| a.1).collect())
}

fn make_cand(g: &G, chain: Vec<usize>, suffix_oh: bool) -> Cand {
    let (oh, subs) = chain_subs(g, &chain, suffix_oh);
    let unsat = unsat_of(g, &chain);
    Cand { chain, oh, unsat, subs }
}

/// Name of the alkyl group rooted at carbon `c` attached to `from` (the attachment carbon is locant 1).
fn alkyl(g: &G, c: usize, from: usize) -> String {
    // carbons of the branch
    type AKey = (std::cmp::Reverse<usize>, std::cmp::Reverse<usize>, std::cmp::Reverse<usize>, Vec<usize>, Vec<usize>);
    let mut best: Option<(Cand, AKey)> = None;
    let mut cut = g.clone();
    cut.bonds.retain(|&(a, b, _)| !((a == c && b == from) || (a == from && b == c)));
    let mut stack = vec![c];
    let mut seen = vec![false; g.n()];
    seen[c] = true;
    let mut mem = vec![];
    while let Some(x) = stack.pop() {
        mem.push(x);
        for (y, _) in cut.nb(x) {
            if !seen[y] && g.el[y] == "C" {
                seen[y] = true;
                stack.push(y);
            }
        }
    }
    for &e in &mem {
        if let Some(p) = cpath(&cut, c, e) {
            let cand = make_cand(&cut, p, false);
            let key = (std::cmp::Reverse(cand.chain.len()), std::cmp::Reverse(cand.unsat.len()), std::cmp::Reverse(cand.subs.len()), cand.subs.iter().map(|s| s.0).collect::<Vec<_>>(), cand.unsat.iter().map(|u| u.0).collect::<Vec<_>>());
            let mut k2 = key.clone();
            k2.3.sort();
            if best.as_ref().is_none_or(|b| k2 < b.1) {
                best = Some((cand, k2));
            }
        }
    }
    let cand = best.map(|b| b.0).unwrap();
    let n = cand.chain.len();
    let pre = prefix_string(&cand.subs, n, cand.subs.len() == 1 && cand.unsat.is_empty() && n <= 2);
    let mut s = String::from(stem(n));
    if cand.unsat.is_empty() {
        s.push_str("yl");
    } else {
        s.push_str(&unsat_part(&cand.unsat, n));
        s.pop(); // the final e is replaced by yl
        s.push_str("yl");
    }
    let simple = pre.is_empty();
    if simple {
        s
    } else {
        format!("({pre}{s})")
    }
}

/// `2,2-dimethyl-3-chloro` style prefix string (alphabetical, grouped); locants dropped for a lone substituent of C1 or C2 when `drop`.
fn prefix_string(subs: &[(usize, String, bool)], n: usize, drop: bool) -> String {
    let mut groups: Vec<(String, bool, Vec<usize>)> = vec![];
    for (l, nm, cx) in subs {
        let nm = nm.trim_matches(|c| c == '(' || c == ')').to_string();
        let nm = if *cx || nm.contains('-') { format!("({nm})") } else { nm };
        let cx = *cx || nm.starts_with('(');
        match groups.iter_mut().find(|g| g.0 == nm) {
            Some(g) => g.2.push(*l),
            None => groups.push((nm, cx, vec![*l])),
        }
    }
    groups.sort_by_key(|g| alpha_key(&g.0));
    let mut parts = vec![];
    for (nm, cx, mut ls) in groups {
        ls.sort();
        let k = ls.len();
        let m = if cx { mult_bis(k) } else { mult(k) };
        let loc = ls.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
        if n == 1 || drop {
            parts.push(format!("{m}{nm}"));
        } else {
            parts.push(format!("{loc}-{m}{nm}"));
        }
    }
    parts.join("-")
}

/// `-1,3-diene` style unsaturation part appended to the stem; ends with `e` (`but-1-ene`, `buta-1,3-diene`).
fn unsat_part(u: &[(usize, u8)], n: usize) -> String {
    let mut s = String::new();
    let groups = [(2u8, "en"), (3, "yn")];
    let mut first = true;
    for (ord, base) in groups {
        let ls: Vec<String> = u.iter().filter(|x| x.1 == ord).map(|x| x.0.to_string()).collect();
        if ls.is_empty() {
            continue;
        }
        if first && ls.len() > 1 {
            s.push('a');
        }
        if n > 2 {
            s.push_str(&format!("-{}-", ls.join(",")));
        }
        s.push_str(&format!("{}{base}", mult(ls.len())));
        first = false;
    }
    s.push('e');
    s
}

/// IUPAC name of an acyclic molecule of C with halogen, OH, ether O and NH2 substituents, C=C and C#C.
pub fn iupac(g: &G) -> Result<Named, String> {
    let cs: Vec<usize> = (0..g.n()).filter(|&i| g.el[i] == "C").collect();
    if cs.is_empty() {
        return Err("no carbon atom".into());
    }
    if cs.len() > 12 {
        return Err("names are built for up to 12 carbons in the parent chain".into());
    }
    type Key = (std::cmp::Reverse<usize>, std::cmp::Reverse<usize>, std::cmp::Reverse<usize>, std::cmp::Reverse<usize>, (Vec<usize>, Vec<usize>, Vec<usize>, Vec<usize>));
    let mut best: Option<(Cand, Key)> = None;
    for &a in &cs {
        for &b in &cs {
            if a > b {
                continue;
            }
            let Some(p) = cpath(g, a, b) else { continue };
            for chain in if a == b { vec![p] } else { vec![p.clone(), p.iter().rev().cloned().collect()] } {
                let cand = make_cand(g, chain, true);
                let key = (std::cmp::Reverse(cand.oh.len()), std::cmp::Reverse(cand.unsat.len()), std::cmp::Reverse(cand.chain.len()), std::cmp::Reverse(cand.subs.len()), orient_key(&cand));
                if best.as_ref().is_none_or(|b| key < b.1) {
                    best = Some((cand, key));
                }
            }
        }
    }
    let cand = best.ok_or("no chain")?.0;
    let n = cand.chain.len();
    let total = cand.subs.len() + cand.oh.len();
    let pre = prefix_string(&cand.subs, n, n == 2 && total == 1 && cand.unsat.is_empty() && cand.oh.is_empty());
    let mut par = String::from(stem(n));
    if cand.unsat.is_empty() {
        par.push_str("an");
    } else {
        let u = unsat_part(&cand.unsat, n);
        par.push_str(u.strip_suffix('e').unwrap_or(&u));
    }
    if cand.oh.is_empty() {
        par.push('e');
    } else {
        let k = cand.oh.len();
        if k > 1 {
            par.push('e');
        }
        let loc = cand.oh.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
        if n > 2 || k > 1 {
            par.push_str(&format!("-{loc}-"));
        }
        par.push_str(&format!("{}ol", mult(k)));
    }
    let name = if pre.is_empty() { par.clone() } else { format!("{pre}{par}") };
    let mut subs: Vec<(usize, String)> = cand.subs.iter().map(|s| (s.0, s.1.clone())).collect();
    subs.sort_by_key(|s| (alpha_key(&s.1), s.0));
    Ok(Named { name, parent: par, chain: cand.chain, subs, oh: cand.oh, unsat: cand.unsat })
}

// ------------------------------------------------------------------ stereochemistry

/// A group on a centre: an atom, or an implicit hydrogen.
pub fn groups(g: &G, c: usize) -> Vec<Option<usize>> {
    let mut v: Vec<Option<usize>> = g.nb(c).iter().map(|x| Some(x.0)).collect();
    for _ in 0..g.h(c) {
        v.push(None);
    }
    v
}

/// Atoms with four different groups.
pub fn chiral_centres(g: &G) -> Vec<usize> {
    (0..g.n())
        .filter(|&i| {
            if g.el[i] != "C" || g.bond_sum(i) + g.h(i) != 4 || g.deg(i) + g.h(i) != 4 {
                return false;
            }
            let strs: Vec<String> = groups(g, i).iter().map(|x| match x {
                Some(w) => format!("{}{}", g.order(i, *w), canon_rooted(g, *w, i)),
                None => "H".into(),
            }).collect();
            let set: BTreeSet<&String> = strs.iter().collect();
            set.len() == 4
        })
        .collect()
}

/// The CIP exploration of a branch: per level, per node, the atomic numbers of its substituents (duplicates for multiple bonds).
fn cip_levels(g: &G, start: Option<usize>, from: usize) -> Vec<Vec<Vec<u8>>> {
    let mut levels = vec![vec![vec![start.map_or(1, |s| atomic_number(&g.el[s]))]]];
    // nodes: (atom, from); duplicates and hydrogens have no atom
    let mut front: Vec<(Option<usize>, usize)> = vec![(start, from)];
    for _ in 0..6 {
        let mut lvl: Vec<Vec<u8>> = vec![];
        let mut next: Vec<(Option<usize>, usize, u8)> = vec![];
        for &(a, f) in &front {
            let mut kids: Vec<(Option<usize>, usize, u8)> = vec![];
            if let Some(a) = a {
                for (w, o) in g.nb(a) {
                    if w != f {
                        kids.push((Some(w), a, atomic_number(&g.el[w])));
                    }
                    if o > 1 && w != f {
                        for _ in 1..o {
                            kids.push((None, a, atomic_number(&g.el[w])));
                        }
                    }
                    if o > 1 && w == f {
                        for _ in 1..o {
                            kids.push((None, a, atomic_number(&g.el[w])));
                        }
                    }
                }
                for _ in 0..g.h(a) {
                    kids.push((None, a, 1));
                }
            }
            kids.sort_by_key(|k| std::cmp::Reverse(k.2));
            lvl.push(kids.iter().map(|k| k.2).collect());
            // duplicates and hydrogens are leaves: they carry no further substituents
            next.extend(kids);
        }
        if lvl.iter().all(|v| v.is_empty()) {
            break;
        }
        levels.push(lvl);
        front = next.iter().map(|k| (k.0, k.1)).collect();
    }
    levels
}

/// The groups of the centre `c` in CIP order, highest priority first.
pub fn cip_order(g: &G, c: usize) -> Vec<Option<usize>> {
    let mut gs = groups(g, c);
    gs.sort_by_key(|a| std::cmp::Reverse(cip_levels(g, *a, c)));
    gs
}

/// R or S from the positions of the four groups in CIP order (highest first); the lowest points away from the viewer.
pub fn rs_from_positions(p: [V3; 4]) -> char {
    let (a, b, c) = (p[0], p[1], p[2]);
    let cr = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let tp = cr[0] * c[0] + cr[1] * c[1] + cr[2] * c[2];
    if tp < 0.0 {
        'R'
    } else {
        'S'
    }
}

/// A double bond with its geometry, read from the `/` and `\` marks.
#[derive(Debug, Clone)]
pub struct DoubleBond {
    pub a: usize,
    pub b: usize,
    /// The higher-priority group on each end.
    pub top: (Option<usize>, Option<usize>),
    pub same_side: bool,
}

impl DoubleBond {
    pub fn ez(&self) -> char {
        if self.same_side {
            'Z'
        } else {
            'E'
        }
    }
    pub fn cis_trans(&self) -> &'static str {
        if self.same_side {
            "cis"
        } else {
            "trans"
        }
    }
}

/// Side (+1 or -1) of the neighbour `s` of the double-bond carbon `c`, from the `/` `\` marks; `None` if unmarked.
fn side(g: &G, c: usize, s: usize) -> Option<i8> {
    let k = g.bonds.iter().position(|x| (x.0 == c && x.1 == s) || (x.0 == s && x.1 == c))?;
    let m = g.dir[k];
    if m == 0 {
        return None;
    }
    Some(if g.bonds[k].0 == c { m } else { -m })
}

/// The stereo double bonds of the molecule (each end has two different groups and the marks fix the geometry).
pub fn double_bonds(g: &G) -> Vec<DoubleBond> {
    let mut out = vec![];
    for &(a, b, o) in &g.bonds {
        if o != 2 || g.el[a] != "C" || g.el[b] != "C" {
            continue;
        }
        let ends = |c: usize, other: usize| -> Option<(Option<usize>, i8, Option<usize>)> {
            let gs: Vec<Option<usize>> = groups(g, c).into_iter().filter(|x| *x != Some(other)).collect();
            if gs.len() != 2 {
                return None;
            }
            // the marked neighbour fixes the side; the other group is on the opposite side
            let marked = gs.iter().find_map(|x| x.and_then(|w| side(g, c, w).map(|sd| (*x, sd))))?;
            let rest = if gs[0] == marked.0 { gs[1] } else { gs[0] };
            Some((marked.0, marked.1, rest))
        };
        let (Some(ea), Some(eb)) = (ends(a, b), ends(b, a)) else { continue };
        // different groups on each end
        let diff = |c: usize, x: Option<usize>, y: Option<usize>| cip_levels(g, x, c) != cip_levels(g, y, c);
        if !diff(a, ea.0, ea.2) || !diff(b, eb.0, eb.2) {
            continue;
        }
        let hi = |c: usize, e: (Option<usize>, i8, Option<usize>)| -> (Option<usize>, i8) {
            if cip_levels(g, e.0, c) > cip_levels(g, e.2, c) {
                (e.0, e.1)
            } else {
                (e.2, -e.1)
            }
        };
        let (ha, hb) = (hi(a, ea), hi(b, eb));
        out.push(DoubleBond { a, b, top: (ha.0, hb.0), same_side: ha.1 == hb.1 });
    }
    out
}

/// Markovnikov addition of HX to the C=C of an alkene: H goes to the carbon with more hydrogens, X to the other.
pub fn markovnikov(g: &G, x: &str) -> Result<G, String> {
    let db = g.bonds.iter().position(|b| b.2 == 2 && g.el[b.0] == "C" && g.el[b.1] == "C").ok_or("no C=C double bond")?;
    let (a, b, _) = g.bonds[db];
    let (target, _) = if g.h(a) < g.h(b) { (a, b) } else if g.h(b) < g.h(a) { (b, a) } else { (a, b) };
    let mut m = g.clone();
    m.bonds[db].2 = 1;
    Ok(grow(&m, x, target))
}

/// Class of a carbocation / carbon: 0 methyl, 1 primary, 2 secondary, 3 tertiary (by the number of carbon neighbours).
pub fn carbon_class(g: &G, c: usize) -> usize {
    g.nb(c).iter().filter(|x| g.el[x.0] == "C").count()
}

// ------------------------------------------------------------------ conformers

/// Ethane torsional energy in kJ/mol at the dihedral `phi` (degrees) between a front and a back C-H bond; 0 = eclipsed (12.1), 60 = staggered (0).
pub fn ethane_energy(phi: f64) -> f64 {
    6.05 * (1.0 + (3.0 * phi.to_radians()).cos())
}

/// Butane torsional energy in kJ/mol at the C-C-C-C dihedral `phi` (degrees): anti 180 = 0, gauche 60 = 3.8, eclipsed 120 = 16, syn 0 = 19.
pub fn butane_energy(phi: f64) -> f64 {
    let (c0, c1, c2, c3) = (9.7667, 2.2667, -0.2667, 7.2333);
    let p = phi.to_radians();
    c0 + c1 * p.cos() + c2 * (2.0 * p).cos() + c3 * (3.0 * p).cos()
}

// ------------------------------------------------------------------ functional groups and series

pub struct Group {
    pub name: &'static str,
    pub general: &'static str,
    pub suffix: &'static str,
    pub prefix: &'static str,
    pub example: &'static str,
    pub smiles: &'static str,
    pub test: &'static str,
}

pub const GROUPS: [Group; 14] = [
    Group { name: "alkane", general: "\\mathrm{C_nH_{2n+2}}", suffix: "-ane", prefix: "alkyl-", example: "butane", smiles: "CCCC", test: "no reaction with bromine water; Cl2 with UV gives substitution" },
    Group { name: "alkene", general: "\\mathrm{C_nH_{2n}}", suffix: "-ene", prefix: "alkenyl-", example: "but-1-ene", smiles: "C=CCC", test: "decolourises orange bromine water" },
    Group { name: "alkyne", general: "\\mathrm{C_nH_{2n-2}}", suffix: "-yne", prefix: "alkynyl-", example: "but-1-yne", smiles: "C#CCC", test: "decolourises bromine water" },
    Group { name: "haloalkane", general: "\\mathrm{R{-}X}", suffix: "none", prefix: "chloro-, bromo-, iodo-", example: "chloroethane", smiles: "CCCl", test: "warm with NaOH(aq), acidify, add AgNO3: AgX precipitate" },
    Group { name: "alcohol", general: "\\mathrm{R{-}OH}", suffix: "-ol", prefix: "hydroxy-", example: "ethanol", smiles: "CCO", test: "acidified K2Cr2O7: orange to green (1 and 2 degree)" },
    Group { name: "ether", general: "\\mathrm{R{-}O{-}R'}", suffix: "none", prefix: "alkoxy-", example: "methoxyethane", smiles: "CCOC", test: "no reaction with sodium or dichromate" },
    Group { name: "aldehyde", general: "\\mathrm{R{-}CHO}", suffix: "-al", prefix: "oxo-", example: "ethanal", smiles: "CC=O", test: "Tollens: silver mirror; Fehling: red precipitate" },
    Group { name: "ketone", general: "\\mathrm{R{-}CO{-}R'}", suffix: "-one", prefix: "oxo-", example: "propanone", smiles: "CC(=O)C", test: "2,4-DNPH: orange precipitate; no silver mirror" },
    Group { name: "carboxylic acid", general: "\\mathrm{R{-}COOH}", suffix: "-oic acid", prefix: "carboxy-", example: "ethanoic acid", smiles: "CC(=O)O", test: "Na2CO3: fizzes, CO2 turns limewater milky" },
    Group { name: "ester", general: "\\mathrm{R{-}COO{-}R'}", suffix: "-oate", prefix: "alkoxycarbonyl-", example: "methyl ethanoate", smiles: "CC(=O)OC", test: "fruity smell; hydrolysed by NaOH(aq)" },
    Group { name: "amine", general: "\\mathrm{R{-}NH_2}", suffix: "-amine", prefix: "amino-", example: "ethylamine", smiles: "CCN", test: "damp red litmus turns blue; fishy smell" },
    Group { name: "amide", general: "\\mathrm{R{-}CONH_2}", suffix: "-amide", prefix: "carbamoyl-", example: "ethanamide", smiles: "CC(=O)N", test: "boil with NaOH: ammonia turns damp red litmus blue" },
    Group { name: "nitrile", general: "\\mathrm{R{-}C{\\equiv}N}", suffix: "-nitrile", prefix: "cyano-", example: "ethanenitrile", smiles: "CC#N", test: "acid hydrolysis gives a carboxylic acid and NH4+" },
    Group { name: "arene", general: "\\mathrm{C_6H_5{-}R}", suffix: "-benzene", prefix: "phenyl-", example: "benzene", smiles: "", test: "no bromine water decolourisation; burns with a sooty flame" },
];

/// A homologous series: its name, the general formula in TeX, the carbons of its first member and its boiling points (degrees C) for
/// n carbons starting at the first member.
pub struct Series {
    pub key: &'static str,
    pub name: &'static str,
    pub general: &'static str,
    pub first: usize,
    pub bp: &'static [f64],
}

pub const SERIES: [Series; 4] = [
    Series { key: "alkane", name: "alkanes", general: "\\mathrm{C_nH_{2n+2}}", first: 1, bp: &[-161.5, -88.6, -42.1, -0.5, 36.1, 68.7, 98.4, 125.7, 150.8, 174.1] },
    Series { key: "alkene", name: "alkenes", general: "\\mathrm{C_nH_{2n}}", first: 2, bp: &[-103.7, -47.6, -6.3, 30.0, 63.4, 93.6, 121.3, 146.9, 170.6] },
    Series { key: "alkyne", name: "alkynes", general: "\\mathrm{C_nH_{2n-2}}", first: 2, bp: &[-84.0, -23.2, 8.1, 40.2, 71.4, 99.7, 126.3, 150.8, 174.0] },
    Series { key: "alcohol", name: "alcohols", general: "\\mathrm{C_nH_{2n+1}OH}", first: 1, bp: &[64.7, 78.4, 97.2, 117.7, 138.0, 157.0, 176.0, 195.0, 213.0, 232.9] },
];

/// Molecular formula of the member with `n` carbons: `(carbons, hydrogens, oxygens)`.
pub fn series_formula(key: &str, n: usize) -> Option<(usize, usize, usize)> {
    match key {
        "alkane" => Some((n, 2 * n + 2, 0)),
        "alkene" if n >= 2 => Some((n, 2 * n, 0)),
        "alkyne" if n >= 2 => Some((n, 2 * n - 2, 0)),
        "alcohol" => Some((n, 2 * n + 2, 1)),
        _ => None,
    }
}

/// Name of the straight-chain member (`pentane`, `hex-1-ene`, `butan-1-ol`).
pub fn series_name(key: &str, n: usize) -> String {
    let s = stem(n);
    match key {
        "alkane" => format!("{s}ane"),
        "alkene" => if n == 2 { "ethene".into() } else { format!("{s}-1-ene") },
        "alkyne" => if n == 2 { "ethyne".into() } else { format!("{s}-1-yne") },
        _ => if n == 1 { "methanol".into() } else { format!("{s}an-1-ol") },
    }
}
