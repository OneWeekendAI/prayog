//! `MathAst`: the typesetter's own expression tree. Every node has a stable `NodeId`
//! (deterministic preorder numbering, so identical input gives identical ids).

/// Index of a node in `MathAst::nodes`; also its preorder number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub u32);

/// TeX atom class, used for inter-atom spacing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Ord,
    Op,
    Bin,
    Rel,
    Open,
    Close,
    Punct,
    Inner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixEnv {
    Plain,
    Paren,
    Bracket,
    Brace,
    VBar,
    DoubleVBar,
    Cases,
}

/// Shape of a stretchy labelled arrow (`\xrightarrow` and friends, and `\ce` arrows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrowKind {
    Right,
    Left,
    Both,
    /// Equilibrium harpoons (rightwards over leftwards).
    Harpoons,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NodeKind {
    /// Sequence of atoms (transparent wrapper, e.g. a command argument).
    Row,
    /// Explicit `{...}` group; behaves as one ordinary atom.
    Group,
    /// A single glyph (already mapped to its math-alphanumeric code point).
    Symbol { ch: char, class: Class },
    /// Large operator glyph (sum, integral, ...). `limits`: explicit `\limits`/`\nolimits`.
    BigOp { ch: char, limits: Option<bool>, default_limits: bool },
    /// Named operator (`\sin`, `\lim`); children are the upright letters.
    OpName { limits: Option<bool>, default_limits: bool },
    /// Children: base, then subscript if `has_sub`, then superscript if `has_sup`.
    Script { has_sub: bool, has_sup: bool },
    /// Children: numerator, denominator. `style`: Some(true) = display, Some(false) = text.
    Frac { rule: bool, style: Option<bool> },
    /// Children: index (if `has_index`), radicand.
    Sqrt { has_index: bool },
    /// `\left..\right`; one child (a Row, possibly containing `Middle` nodes).
    Delimited { open: Option<char>, close: Option<char> },
    Middle { ch: char },
    /// `\big \Big \bigg \Bigg` (+ l/r/m): a delimiter of fixed size level 1..=4.
    BigDelim { ch: char, level: u8, class: Class },
    /// `\phantom` (both), `\hphantom` (width only), `\vphantom` (height and depth only); one child.
    Phantom { h: bool, v: bool },
    /// One child: the base.
    Accent { ch: char, wide: bool },
    Overline,
    Underline,
    /// `\text{..}`: children are upright symbols and spaces.
    Text,
    /// Horizontal space in em (scaled by the current style size).
    Space(f32),
    /// Stretchy arrow with a label above (first child, possibly empty) and, if `has_below`,
    /// a label below (second child). The arrow grows to fit the wider label.
    XArrow { kind: ArrowKind, has_below: bool },
    /// Children: cells, row-major, `rows * cols` of them.
    Matrix { env: MatrixEnv, rows: usize, cols: usize },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: NodeId,
    pub kind: NodeKind,
    pub children: Vec<NodeId>,
    pub parent: Option<NodeId>,
    /// Colour set directly on this node (`\color`).
    pub color: Option<String>,
    /// Label set directly on this node (`\id{name}{..}`).
    pub label: Option<String>,
}

/// Parser output tree before ids are assigned.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PNode {
    pub kind: NodeKind,
    pub children: Vec<PNode>,
    pub color: Option<String>,
    pub label: Option<String>,
}

impl PNode {
    pub fn new(kind: NodeKind, children: Vec<PNode>) -> PNode {
        PNode { kind, children, color: None, label: None }
    }
    pub fn leaf(kind: NodeKind) -> PNode {
        PNode::new(kind, Vec::new())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MathAst {
    pub nodes: Vec<Node>,
    pub root: NodeId,
}

impl MathAst {
    pub(crate) fn from_tree(root: PNode) -> MathAst {
        let mut nodes = Vec::new();
        fn go(p: PNode, parent: Option<NodeId>, nodes: &mut Vec<Node>) -> NodeId {
            let id = NodeId(nodes.len() as u32);
            nodes.push(Node { id, kind: p.kind, children: Vec::new(), parent, color: p.color, label: p.label });
            let kids: Vec<NodeId> = p.children.into_iter().map(|c| go(c, Some(id), nodes)).collect();
            nodes[id.0 as usize].children = kids;
            id
        }
        let root = go(root, None, &mut nodes);
        MathAst { nodes, root }
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0 as usize]
    }

    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(id.0 as usize)
    }

    pub fn contains(&self, id: NodeId) -> bool {
        (id.0 as usize) < self.nodes.len()
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.get(id).and_then(|n| n.parent)
    }

    /// Parents of `id`, nearest first, ending at the root.
    pub fn ancestors(&self, id: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut cur = self.parent(id);
        while let Some(p) = cur {
            out.push(p);
            cur = self.parent(p);
        }
        out
    }

    /// All nodes below `id` in preorder (excluding `id`).
    pub fn descendants(&self, id: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let Some(n) = self.get(id) else { return out };
        let mut stack: Vec<NodeId> = n.children.iter().rev().copied().collect();
        while let Some(c) = stack.pop() {
            out.push(c);
            stack.extend(self.node(c).children.iter().rev().copied());
        }
        out
    }

    /// First node (preorder) whose own label is `label`.
    pub fn find_label(&self, label: &str) -> Option<NodeId> {
        self.nodes.iter().find(|n| n.label.as_deref() == Some(label)).map(|n| n.id)
    }

    /// Colour of `id`, inherited from the nearest coloured ancestor-or-self.
    pub fn effective_color(&self, id: NodeId) -> Option<&str> {
        let mut cur = Some(id);
        while let Some(c) = cur {
            let n = self.node(c);
            if let Some(col) = &n.color {
                return Some(col);
            }
            cur = n.parent;
        }
        None
    }
}
