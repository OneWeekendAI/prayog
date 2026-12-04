//! number_theory: closed-form checks of the pure arithmetic and of the tool through its interface.
use prayog_tools::tools::number_theory::{equation, exponents, factor_tree, factorize, gcd, lcm, mod_add, sieve, sieve_steps, times_table};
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
fn ints(v: &Value) -> Vec<u64> {
    v.as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect()
}

#[test]
fn primes_up_to_100_and_30() {
    let p = sieve(100);
    assert_eq!((p.len(), *p.last().unwrap()), (25, 97));
    assert_eq!(sieve(30), vec![2, 3, 5, 7, 11, 13, 17, 19, 23, 29]);
    assert_eq!(sieve(1), Vec::<u32>::new());
}

#[test]
fn sieve_steps_strike_multiples_from_p_squared() {
    let st = sieve_steps(30);
    assert_eq!(st.iter().map(|s| s.0).collect::<Vec<_>>(), vec![2, 3, 5], "primes up to sqrt(30)");
    assert_eq!(st[0].1, (4..=30).step_by(2).collect::<Vec<u32>>());
    assert_eq!(st[1].1, vec![9, 12, 15, 18, 21, 24, 27, 30]);
}

#[test]
fn factorisation_gcd_lcm() {
    let f = factorize(360);
    assert_eq!(f, vec![2, 2, 2, 3, 3, 5]);
    let ex = exponents(&f);
    assert_eq!(equation(360, &ex, false), "360 = 2^3 * 3^2 * 5");
    for n in [2u64, 97, 360, 4096, 65536, 99991, 100000] {
        assert_eq!(factorize(n).iter().product::<u64>(), n, "product reproduces {n}");
    }
    assert_eq!((gcd(48, 180), lcm(48, 180)), (12, 720));
    assert_eq!(gcd(48, 180) * lcm(48, 180), 48 * 180);
    assert_eq!(mod_add(9, 7, 12), 4);
    assert_eq!(mod_add(-1, 0, 12), 11);
    assert_eq!(times_table(10, 2)[3], (3, 6));
    assert_eq!(times_table(10, 2)[7], (7, 4));
}

#[test]
fn tree_shape() {
    let t = factor_tree(97);
    assert_eq!(t.len(), 1, "a prime is a single leaf");
    assert!(t[0].prime);
    let t = factor_tree(360);
    let leaves: Vec<u64> = t.iter().filter(|n| n.prime).map(|n| n.value).collect();
    assert_eq!(leaves, vec![2, 2, 2, 3, 3, 5]);
}

#[test]
fn sieve_tool_100() {
    let mut s = setup();
    let o = run(&mut s, "number_theory", json!({"mode": "sieve", "n": 100, "id": "sv"}));
    assert_eq!(o.data["count"], 25);
    let p = ints(&o.data["primes"]);
    assert_eq!(*p.last().unwrap(), 97);
    assert_eq!(o.data["steps"].as_array().unwrap().len(), 4, "2, 3, 5, 7");
    assert_eq!(ints(&o.data["steps"][0]["struck"])[..3], [4, 6, 8]);
    for id in ["sv", "sv_c1", "sv_c100", "sv_b97", "sv_cap"] {
        assert!(has(&s, id), "{id}");
    }
    assert!(!has(&s, "sv_b96"));
}

#[test]
fn sieve_30_data() {
    let mut s = setup();
    let o = run(&mut s, "number_theory", json!({"mode": "sieve", "n": 30, "cols": 6}));
    assert_eq!(ints(&o.data["primes"]), vec![2, 3, 5, 7, 11, 13, 17, 19, 23, 29]);
    assert_eq!(ints(&o.data["steps"][0]["struck"]), (4..=30).step_by(2).collect::<Vec<u64>>());
}

#[test]
fn clock_add_and_times() {
    let mut s = setup();
    let o = run(&mut s, "number_theory", json!({"mode": "clock", "m": 12, "add": [9, 7], "id": "ck"}));
    assert_eq!(o.data["result"], 4);
    assert_eq!(ints(&o.data["residues"]), (0..12).collect::<Vec<u64>>());
    for id in ["ck_pt0", "ck_lb11", "ck_start", "ck_hop7", "ck_result"] {
        assert!(has(&s, id), "{id}");
    }
    assert!(!has(&s, "ck_hop8"));
    let o = run(&mut s, "number_theory", json!({"mode": "clock", "m": 10, "times": 2, "id": "tt"}));
    let ch = o.data["chords"].as_array().unwrap();
    assert_eq!(ch.len(), 10);
    for (i, c) in ch.iter().enumerate() {
        assert_eq!((c[0].as_u64().unwrap(), c[1].as_u64().unwrap()), (i as u64, (2 * i as u64) % 10));
    }
    assert!(has(&s, "tt_ch3") && has(&s, "tt_ch5") && !has(&s, "tt_ch0"), "only the fixed point 0 draws no chord (5 goes to 0)");
}

#[test]
fn factor_tree_tool() {
    let mut s = setup();
    let o = run(&mut s, "number_theory", json!({"mode": "factor_tree", "n": 360, "id": "ft"}));
    assert_eq!(ints(&o.data["factors"]), vec![2, 2, 2, 3, 3, 5]);
    assert_eq!(o.data["exponents"], json!({"2": 3, "3": 2, "5": 1}));
    assert_eq!(o.data["equation"], "360 = 2^3 * 3^2 * 5");
    assert!(has(&s, "ft_n0") && has(&s, "ft_eq"));
    let o = run(&mut s, "number_theory", json!({"mode": "factor_tree", "n": 97, "id": "pr"}));
    assert_eq!(ints(&o.data["factors"]), vec![97]);
    assert!(has(&s, "pr_n0") && !has(&s, "pr_n1"), "single leaf");
    let o = run(&mut s, "number_theory", json!({"mode": "factor_tree", "n": 48, "with": 180, "id": "gl"}));
    assert_eq!((o.data["gcd"].as_u64(), o.data["lcm"].as_u64()), (Some(12), Some(720)));
    assert_eq!(ints(&o.data["with"]["factors"]), vec![2, 2, 3, 3, 5]);
    assert!(has(&s, "gl_w_n0") && has(&s, "gl_gl"));
}

#[test]
fn errors() {
    let mut s = setup();
    assert!(fail(&mut s, "number_theory", json!({"mode": "sieve", "n": 401})).contains("between 2 and 400"));
    assert!(fail(&mut s, "number_theory", json!({"mode": "sieve", "n": 1})).contains("between 2 and 400"));
    assert!(fail(&mut s, "number_theory", json!({"mode": "factor_tree", "n": 100001})).contains("100000"));
    assert!(fail(&mut s, "number_theory", json!({"mode": "factor_tree", "n": 1})).contains("between 2"));
    assert!(fail(&mut s, "number_theory", json!({"mode": "clock", "m": 25})).contains("between 2 and 24"));
    assert!(fail(&mut s, "number_theory", json!({"mode": "clock", "m": 1})).contains("between 2 and 24"));
    assert!(fail(&mut s, "number_theory", json!({"mode": "nope"})).contains("unknown mode"));
    assert!(fail(&mut s, "number_theory", json!({"mode": "sieve", "n": 30, "m": 5})).contains("not used"));
}
