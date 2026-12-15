//! Match helper output to input rows without exposing user labels to tool-specific name limits.
use crate::{Result, Row, tree::Node};
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct ToolIds {
    pending: HashMap<String, usize>,
}

impl ToolIds {
    /// Keep every token within the ten ASCII columns of a strict PHYLIP label.
    pub fn issue(&mut self, index: usize) -> Result<String> {
        let index =
            u32::try_from(index).map_err(|_| "Too many rows for external tool identifiers")?;
        let id = format!("SV{index:08X}");
        self.pending.insert(id.clone(), index as usize);
        Ok(id)
    }

    pub fn take(&mut self, token: &str) -> Result<usize> {
        self.pending.remove(token).ok_or_else(|| {
            "The tool returned an unknown, truncated or duplicate taxon identifier".into()
        })
    }

    pub fn finish(self) -> Result<()> {
        if self.pending.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "The tool omitted {} input rows",
                self.pending.len()
            ))
        }
    }

    pub fn restore_tree(mut self, mut root: Node, rows: &[Row]) -> Result<Node> {
        fn visit(ids: &mut ToolIds, node: &mut Node, rows: &[Row]) -> Result<()> {
            if node.children.is_empty() {
                let index = ids.take(&node.label)?;
                node.label.clone_from(&rows[index].name)
            }
            for child in &mut node.children {
                visit(ids, child, rows)?
            }
            Ok(())
        }
        visit(&mut self, &mut root, rows)?;
        self.finish()?;
        Ok(root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree;

    #[test]
    fn tokens_are_short_exact_and_single_use() {
        let mut ids = ToolIds::default();
        let a = ids.issue(0).unwrap();
        let b = ids.issue(90000001).unwrap();
        let c = ids.issue(u32::MAX as usize).unwrap();
        for token in [&a, &b, &c] {
            assert_eq!(token.len(), 10);
            assert!(token.bytes().all(|c| c.is_ascii_alphanumeric()));
            assert!(ids.take(&token[..9]).is_err());
        }
        assert_eq!(ids.take(&b).unwrap(), 90000001);
        assert!(ids.take(&b).is_err());
        assert_eq!(ids.take(&a).unwrap(), 0);
        assert!(ids.finish().is_err());
    }

    #[test]
    fn only_tree_tips_are_mapped_and_every_input_must_return() {
        let mut rows = vec![Row::new("SV00000001"), Row::new("a, 'name': β (x)")];
        rows[1].name.push_str(&"漢字".repeat(300));
        let ids = || {
            let mut ids = ToolIds::default();
            ids.issue(0).unwrap();
            ids.issue(1).unwrap();
            ids
        };
        let t = tree::parse("(SV00000001:1,SV00000000:2)SV00000001;").unwrap();
        let restored = ids().restore_tree(t, &rows).unwrap();
        assert_eq!(restored.label, "SV00000001");
        assert_eq!(
            restored.tips(),
            [rows[1].name.as_str(), rows[0].name.as_str()]
        );
        assert_eq!(tree::parse(&restored.newick()).unwrap(), restored);
        for bad in [
            "(SV00000000,SV00000000);",
            "(SV00000000,SV00000002);",
            "SV00000000;",
        ] {
            assert!(
                ids()
                    .restore_tree(tree::parse(bad).unwrap(), &rows)
                    .is_err()
            );
        }
    }
}
