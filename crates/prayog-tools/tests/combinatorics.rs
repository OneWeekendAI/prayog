//! combinatorics: closed-form checks of the pure counting and of the tool through its interface.
use prayog_tools::tools::combinatorics::{binomial_row, combinations, comb, even_positions, factorial, perm, permutations};
use prayog_tools::{call, Outcome, Session};
use serde_json::{json, Value};

fn setup() -> Session {
    let mut s = Session::default();
    s.enabled = prayog_tools::toolsets().iter().map(|t| t.0.to_string()).collect();
    run(&mut s, "scene_new", json!({}));
    s
}
fn run(s: &mut Session, tool: &str, args: Value) -> Outcome {
    call(s, tool, args).unwrap_or_else(|e| panic!("{tool} failed: {e}"))
}
fn fail(s: &mut Session, tool: &str, args: Value) -> String {
    call(s, tool, args).err().map(|e| e.to_string()).unwrap_or_else(|| panic!("{tool} should fail"))
}
fn has(s: &Session, id: &str) -> bool {
    s.scene()["objects"].as_array().unwrap().iter().any(|o| o["id"] == id)
}

#[test]
fn small_counts() {
    assert_eq!(comb(5, 2).unwrap(), 10);
    assert_eq!(comb(10, 3).unwrap(), 120);
    assert_eq!(perm(4, 2).unwrap(), 12);
    assert_eq!(factorial(5).unwrap(), 120);
    assert_eq!(factorial(0).unwrap(), 1);
    assert_eq!(comb(52, 5).unwrap(), 2_598_960);
}

#[test]
fn symmetry_pascal_identity_and_row_sums() {
    for n in 0..=30u32 {
        for k in 0..=n {
            assert_eq!(comb(n, k).unwrap(), comb(n, n - k).unwrap(), "C({n},{k}) symmetric");
            if n >= 1 && k >= 1 && k < n {
                assert_eq!(comb(n, k).unwrap(), comb(n - 1, k - 1).unwrap() + comb(n - 1, k).unwrap(), "Pascal at ({n},{k})");
            }
        }
        let row = binomial_row(n).unwrap();
        assert_eq!(row.iter().sum::<u128>(), 1u128 << n, "row {n} sums to 2^n");
        assert_eq!((0..=n).map(|k| comb(n, k).unwrap()).sum::<u128>(), 1u128 << n);
    }
}

#[test]
fn row_six() {
    assert_eq!(binomial_row(6).unwrap(), vec![1, 6, 15, 20, 15, 6, 1]);
}

#[test]
fn hockey_stick() {
    let (n, k) = (7u32, 2u32);
    let sum: u128 = (k..=n).map(|i| comb(i, k).unwrap()).sum();
    assert_eq!(sum, comb(n + 1, k + 1).unwrap());
    assert_eq!(sum, 56);
}

#[test]
fn overflow_is_an_error() {
    assert!(factorial(34).is_ok() && factorial(35).is_err());
    assert!(comb(200, 100).is_err());
    assert!(perm(40, 40).is_err());
    assert!(comb(3, 4).is_err() && perm(3, 4).is_err());
}

#[test]
fn generators() {
    let p = permutations(4, 4);
    assert_eq!(p.len(), 24);
    let mut d = p.clone();
    d.sort();
    d.dedup();
    assert_eq!(d.len(), 24, "all distinct");
    assert_eq!(p, d, "lexicographic");
    assert_eq!(permutations(4, 2).len(), 12);
    let c = combinations(5, 3);
    assert_eq!(c.len(), 10);
    let mut sorted = c.clone();
    sorted.sort();
    assert_eq!(c, sorted, "lexicographic");
    assert_eq!(c[0], vec![0, 1, 2]);
    assert_eq!(c[9], vec![2, 3, 4]);
    assert!(c.iter().all(|v| v.windows(2).all(|w| w[0] < w[1])));
}

#[test]
fn evens_in_row_four() {
    let row = binomial_row(4).unwrap();
    assert_eq!(row, vec![1, 4, 6, 4, 1]);
    assert_eq!(even_positions(&row), vec![1, 2, 3]);
}

#[test]
fn pascal_tool() {
    let mut s = setup();
    let o = run(&mut s, "combinatorics", json!({"mode": "pascal", "rows": 8, "highlight": {"n": 6, "k": 2}, "id": "p"}));
    assert_eq!(o.data["rows"][6], json!([1, 6, 15, 20, 15, 6, 1]));
    assert_eq!(o.data["row_sums"], json!([1, 2, 4, 8, 16, 32, 64, 128]));
    assert_eq!(o.data["marked"], json!([[6, 2]]));
    assert!(o.data["caption"].as_str().unwrap().contains("C(6,2) = 15"));
    for id in ["p_c0_0", "p_c7_7", "p_m6_2", "p_s6", "p_cap"] {
        assert!(has(&s, id), "{id}");
    }
    assert!(!has(&s, "p_c8_0"));
    let o = run(&mut s, "combinatorics", json!({"mode": "pascal", "rows": 5, "highlight": "evens", "id": "e"}));
    let marked = o.data["marked"].as_array().unwrap();
    assert_eq!(marked.iter().filter(|m| m[0] == 4).count(), 3, "row 4 has 3 even cells");
    assert!(has(&s, "e_m4_1") && has(&s, "e_m4_2") && has(&s, "e_m4_3") && !has(&s, "e_m4_0"));
    run(&mut s, "combinatorics", json!({"mode": "pascal", "rows": 14, "highlight": "row_sums", "id": "r"}));
    assert!(has(&s, "r_s13") && has(&s, "r_c13_13"));
}

#[test]
fn arrangements_tool() {
    let mut s = setup();
    let o = run(&mut s, "combinatorics", json!({"mode": "arrangements", "items": ["A", "B", "C", "D"], "r": 2, "id": "a"}));
    assert_eq!(o.data["count"], 12);
    assert_eq!(o.data["formula"], "P(4,2)=12");
    assert_eq!(o.data["list"][0], json!(["A", "B"]));
    assert_eq!(o.data["list"][1], json!(["A", "C"]));
    assert!(has(&s, "a_ch11") && !has(&s, "a_ch12") && has(&s, "a_cap"));
    let o = run(&mut s, "combinatorics", json!({"mode": "arrangements", "items": ["a", "b", "c", "d", "e"], "r": 2, "order": false, "id": "c"}));
    assert_eq!((o.data["count"].clone(), o.data["formula"].clone()), (json!(10), json!("C(5,2)=10")));
    let o = run(&mut s, "combinatorics", json!({"mode": "arrangements", "items": ["A", "B", "C", "D"], "id": "all"}));
    assert_eq!(o.data["count"], 24);
    let o = run(&mut s, "combinatorics", json!({"mode": "arrangements", "items": ["1", "2", "3", "4", "5", "6"], "id": "big"}));
    assert_eq!(o.data["count"], 720);
    assert_eq!(o.data["list"].as_array().unwrap().len(), 120, "capped");
    assert!(has(&s, "big_ch119") && !has(&s, "big_ch120"));
}

#[test]
fn errors() {
    let mut s = setup();
    let seven = json!(["a", "b", "c", "d", "e", "f", "g"]);
    assert!(fail(&mut s, "combinatorics", json!({"mode": "arrangements", "items": seven})).contains("1 to 6"));
    assert!(fail(&mut s, "combinatorics", json!({"mode": "arrangements", "items": ["a", "b"], "r": 3})).contains("larger than"));
    assert!(fail(&mut s, "combinatorics", json!({"mode": "arrangements", "items": ["a", "b", "a"]})).contains("duplicate"));
    assert!(fail(&mut s, "combinatorics", json!({"mode": "pascal", "rows": 0})).contains("between 1 and 14"));
    assert!(fail(&mut s, "combinatorics", json!({"mode": "pascal", "rows": 15})).contains("between 1 and 14"));
    assert!(fail(&mut s, "combinatorics", json!({"mode": "pascal", "rows": 5, "highlight": {"n": 5, "k": 1}})).contains("outside"));
    assert!(fail(&mut s, "combinatorics", json!({"mode": "pascal", "rows": 5, "highlight": {"n": 3, "k": 4}})).contains("at most"));
    assert!(fail(&mut s, "combinatorics", json!({"mode": "nope"})).contains("unknown mode"));
    assert!(fail(&mut s, "combinatorics", json!({"mode": "pascal", "rows": 5, "items": ["a"]})).contains("not used"));
}

#[test]
fn counting_tree_leaves_are_the_product() {
    let mut s = setup();
    let o = run(&mut s, "combinatorics", json!({"mode": "tree", "levels": [3, 2, 2], "id": "t"}));
    assert_eq!(o.data["count"], 12, "leaves = 3 x 2 x 2");
    assert_eq!(o.data["nodes"], 22, "1 + 3 + 6 + 12");
    let objs = s.scene()["objects"].as_array().unwrap().clone();
    let count = |pre: &str| objs.iter().filter(|o| o["id"].as_str().is_some_and(|i| i.starts_with(pre))).count();
    assert_eq!(count("t_n"), 22, "one node object per tree node");
    assert_eq!(count("t_o"), 12, "one outcome label per leaf");
    assert_eq!(count("t_e"), 21, "one edge per non-root node");
    let outs: Vec<String> = o.data["outcomes"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    assert_eq!(outs[0], "111");
    assert_eq!(outs[11], "322");
    let mut u = outs.clone();
    u.sort();
    u.dedup();
    assert_eq!(u.len(), 12, "outcomes are distinct");
    let o = run(&mut s, "combinatorics", json!({"mode": "tree", "levels": [2, 2], "labels": [["H", "T"], ["H", "T"]], "id": "c"}));
    assert_eq!(o.data["outcomes"], json!(["HH", "HT", "TH", "TT"]));
    assert!(fail(&mut s, "combinatorics", json!({"mode": "tree", "levels": [6, 6, 6]})).contains("60"));
    assert!(fail(&mut s, "combinatorics", json!({"mode": "tree"})).contains("levels"));
}
