//! Borrowed tables or linear Script metadata generators; no owned backing.
use crate::script::ScriptProgram;

type Generate<T> = fn(&ScriptProgram, &mut usize, &mut usize) -> Option<T>;

#[derive(Debug, Clone, Copy)]
enum Source<'a, T: Copy> {
    One(T),
    Borrowed(&'a [T]),
    Script {
        program: &'a ScriptProgram,
        count: usize,
        next: Generate<T>,
    },
}

/// Immutable descriptor values. Generated records borrow their original program.
#[derive(Debug, Clone, Copy)]
#[must_use]
pub(crate) struct DescriptorValues<'a, T: Copy>(Source<'a, T>);

impl<'a, T: Copy> DescriptorValues<'a, T> {
    pub(crate) const fn one(value: T) -> Self {
        Self(Source::One(value))
    }
    pub(crate) const fn borrowed(values: &'a [T]) -> Self {
        Self(Source::Borrowed(values))
    }

    pub(crate) const fn script(
        program: &'a ScriptProgram,
        count: usize,
        next: Generate<T>,
    ) -> Self {
        Self(Source::Script {
            program,
            count,
            next,
        })
    }

    pub(crate) fn iter(&self) -> DescriptorIter<'a, T> {
        let remaining = match self.0 {
            Source::One(_) => 1,
            Source::Borrowed(values) => values.len(),
            Source::Script { count, .. } => count,
        };
        DescriptorIter {
            values: *self,
            position: 0,
            emitted: 0,
            remaining,
        }
    }
}

pub(crate) struct DescriptorIter<'a, T: Copy> {
    values: DescriptorValues<'a, T>,
    position: usize,
    emitted: usize,
    remaining: usize,
}

impl<T: Copy> Iterator for DescriptorIter<'_, T> {
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        let value = match self.values.0 {
            Source::One(value) => Some(value),
            Source::Borrowed(values) => {
                let value = values.get(self.position).copied();
                self.position += 1;
                value
            }
            Source::Script { program, next, .. } => {
                next(program, &mut self.position, &mut self.emitted)
            }
        };
        if value.is_some() {
            self.remaining -= 1;
        } else {
            self.remaining = 0;
        }
        value
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl<T: Copy> ExactSizeIterator for DescriptorIter<'_, T> {}
impl<T: Copy> std::iter::FusedIterator for DescriptorIter<'_, T> {}

impl<'a, T: Copy> IntoIterator for DescriptorValues<'a, T> {
    type Item = T;
    type IntoIter = DescriptorIter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl<'a, T: Copy> IntoIterator for &DescriptorValues<'a, T> {
    type Item = T;
    type IntoIter = DescriptorIter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
