//! Each file keeps its own geometry, material palette and local group indices.
//! The virtual root (0) spans all visible files. Only picking IDs are remapped.
use super::*;
use model::Group;
use std::{ops::Range, sync::Arc};

#[derive(Clone)]
pub struct Layer {
    pub path: PathBuf,
    pub role: Role,
    pub name: String,
    pub model: Arc<Model>,
    pub base: usize,
    pub visible: bool,
}

#[derive(Default, Clone)]
pub struct Scene {
    pub files: Vec<Layer>,
    pub root: Group,
    pub skipped: usize,
    pub visible_count: usize,
    pub summaries: [String; 2],
}

impl Scene {
    pub fn add(&mut self, path: PathBuf, role: Role, model: Model) -> model::Result<()> {
        if self.files.iter().any(|f| f.path == path) {
            return Err("이미 열린 파일입니다.");
        }
        if self.root.end.max(1).saturating_add(model.groups.len()) >= u32::MAX as usize {
            return Err("표시할 그룹 수를 초과했습니다.");
        }
        let original = path.file_name().unwrap_or_default().to_string_lossy();
        let mut name = original.to_string();
        let mut n = 2;
        while self.files.iter().any(|f| f.name == name) {
            name = format!("{original} ({n})");
            n += 1;
        }
        self.files.push(Layer {
            path,
            role,
            name,
            model: Arc::new(model),
            base: 0,
            visible: true,
        });
        self.reindex();
        Ok(())
    }

    pub fn reindex(&mut self) {
        self.root = Group {
            end: 1,
            ..Default::default()
        };
        self.visible_count = 0;
        self.skipped = 0;
        for file in &mut self.files {
            file.base = self.root.end;
            self.root.end += file.model.groups.len();
            if !file.visible {
                continue;
            }
            self.visible_count += 1;
            let root = &file.model.groups[0];
            self.root.count += root.count;
            self.root.bounds.add(root.bounds.lo);
            self.root.bounds.add(root.bounds.hi);
            self.skipped += file.model.skipped;
        }
        self.summaries = Role::ALL.map(|role| analysis::summary(self, role));
        self.root.name = format!("표시 중인 파일 {}개", self.visible_count);
    }

    pub fn local(&self, id: usize) -> (&Layer, usize) {
        debug_assert!(id > 0 && id < self.root.end);
        let file = &self.files[self.files.partition_point(|f| f.base <= id) - 1];
        (file, id - file.base)
    }

    pub fn group(&self, id: usize) -> &Group {
        if id == 0 {
            return &self.root;
        }
        let (file, i) = self.local(id);
        &file.model.groups[i]
    }

    pub fn range(&self, id: usize) -> Range<usize> {
        if id == 0 {
            return 0..self.root.end;
        }
        let (file, i) = self.local(id);
        id..file.base + file.model.groups[i].end
    }

    pub fn path(&self, id: usize) -> String {
        if id == 0 {
            if self.visible_count == 1 {
                let file = self.files.iter().find(|f| f.visible).unwrap();
                return format!("{}  /  {}", file.name, file.model.groups[0].name);
            }
            return self.root.name.clone();
        }
        let (file, i) = self.local(id);
        format!("{}  /  {}", file.name, file.model.path(i))
    }

    pub fn title(&self, focus: usize) -> String {
        if focus != 0 {
            let (file, local) = self.local(focus);
            return format!(
                "단독 보기    /    {}",
                if local == 0 {
                    &file.name
                } else {
                    &file.model.groups[local].name
                }
            );
        }
        if self.files.len() == 1 {
            let f = &self.files[0];
            format!(
                "{}    /    {}",
                f.name,
                if f.model.binary { "RVM" } else { "REV" }
            )
        } else {
            format!(
                "통합 모델    /    파일 {}개 중 {}개 표시",
                self.files.len(),
                self.visible_count
            )
        }
    }
}
