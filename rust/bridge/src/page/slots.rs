use super::{frame::Writer, media_slots};
use loom_render::{geometry::Affine, page_paint::PagePaint};
use loom_runtime::{model::Frame, page::Page};

fn turn(t: Affine) -> [f64; 6] {
    [t.a, t.b, t.c, t.d, t.tx, t.ty]
}

pub(super) fn write(page: &mut Page<'_>, w: &mut Writer) -> Option<()> {
    page.ensure_display().ok()?;
    let shown = page.snapshot().ok()?;
    let window = Frame { x: 0., y: 0., width: shown.viewport.width, height: shown.viewport.height };
    let paint = PagePaint::new(shown.session);
    let mut slots = Vec::new();
    for slot in paint.clipped_media_places(shown.layout, shown.display).ok()? {
        let seen = slot.seen(window);
        let is_seen = !slot.held && slot.opacity > 0. && seen.width > 0. && seen.height > 0.;
        if is_seen && !slot.slot.source.is_empty() && !media_slots::is_layer(shown.session, slot.layer.instance as usize) {
            slots.push((slot, seen));
        }
    }
    w.count(slots.len())?;
    for (place, seen) in slots {
        let node = shown.session.instances().get(place.layer.instance as usize)?.node;
        let shape = paint.corners(shown.layout, &place.layer).ok()?;
        w.u64(place.slot.identity.0)?;
        w.u32(node.0)?;
        w.string(&place.slot.source)?;
        w.rect(place.layer.frame)?;
        w.floats(&shape.radii.map(f64::from))?;
        w.byte(shape.smooth.into())?;
        w.floats(&turn(place.transform))?;
        w.floats(&[place.opacity])?;
        w.rect(seen)?;
        w.count(place.clips.len())?;
        for clip in place.clips {
            w.rect(clip.shell.frame)?;
            w.floats(&clip.shell.radii)?;
            w.byte(clip.shell.smooth.into())?;
            w.floats(&turn(clip.transform))?;
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use crate::page::motion_tests::{packet, test_page};
    use loom_runtime::session::Input;

    #[derive(Clone, Debug, PartialEq)]
    struct Clip {
        frame: [f64; 4],
        radii: [f64; 4],
        turn: [f64; 6],
    }

    #[derive(Debug)]
    struct Slot {
        id: u64,
        name: String,
        frame: [f64; 4],
        radii: [f64; 4],
        turn: [f64; 6],
        opacity: f64,
        seen: [f64; 4],
        clips: Vec<Clip>,
    }

    struct Reader<'a>(&'a [u8]);

    impl Reader<'_> {
        fn take<const N: usize>(&mut self) -> [u8; N] {
            let (head, rest) = self.0.split_at(N);
            self.0 = rest;
            head.try_into().unwrap()
        }

        fn count(&mut self) -> usize {
            u32::from_le_bytes(self.take()) as usize
        }

        fn floats<const N: usize>(&mut self) -> [f64; N] {
            [(); N].map(|()| f64::from_le_bytes(self.take()))
        }

        fn clip(&mut self) -> Clip {
            let (frame, radii) = (self.floats(), self.floats());
            self.take::<1>();
            Clip { frame, radii, turn: self.floats() }
        }

        fn slot(&mut self) -> Slot {
            let id = u64::from_le_bytes(self.take());
            self.take::<4>();
            let length = self.count();
            let (name, rest) = self.0.split_at(length);
            self.0 = rest;
            let name = String::from_utf8(name.to_vec()).unwrap();
            let (frame, radii) = (self.floats(), self.floats());
            self.take::<1>();
            let (turn, [opacity], seen) = (self.floats(), self.floats(), self.floats());
            let clips = (0..self.count()).map(|_| self.clip()).collect();
            Slot { id, name, frame, radii, turn, opacity, seen, clips }
        }
    }

    fn slots(page: u64) -> Vec<Slot> {
        let bytes = crate::page::queries::query(page, &[Input::Text("slots")]).unwrap();
        let mut reader = Reader(&bytes);
        let slots = (0..reader.count()).map(|_| reader.slot()).collect();
        assert!(reader.0.is_empty());
        slots
    }

    #[test]
    fn slots_in_sight_come_in_paint_order_with_their_place_on_the_page() {
        let page = test_page(r##"
ZStack(alignment: .topLeading) {
    ZStack(alignment: .topLeading) {
        Media("rounded").frame(width: 40, height: 40).cornerRadius(6)
    }.frame(width: 40, height: 40).cornerRadius(12).clip().offset(x: 10, y: 20)
    Media("faded").frame(width: 30, height: 30).opacity(0.5).offset(x: 100, y: 0)
    ZStack(alignment: .topLeading) {
        Media("scaled").frame(width: 20, height: 20)
    }.frame(width: 20, height: 20).scale(1.5).opacity(0.5).offset(x: 200, y: 5)
    Media("hidden").frame(width: 30, height: 30).opacity(0)
    Media("away").frame(width: 30, height: 30).offset(x: 1000, y: 0)
    Media("last").frame(width: 30, height: 30).offset(x: 150, y: 0).zIndex(-1)
    ScrollView {
        LazyVStack(spacing: 0) {
            for row in ["first", "second", "third", "fourth", "fifth", "sixth"] key row { Media(row).frame(width: 50, height: 30) }
        }
    }.frame(width: 50, height: 75).offset(x: 10, y: 100)
}.frame(width: 400, height: 700)
"##);
        let shown = slots(page);
        let names: Vec<_> = shown.iter().map(|slot| slot.name.as_str()).collect();
        assert_eq!(names, ["last", "rounded", "faded", "scaled", "first", "second", "third"]);
        let place = |a: f64, tx, ty| [a, 0., 0., a, tx, ty];
        let clip = |frame, radius, turn| Clip { frame, radii: [radius; 4], turn };
        let round = clip([0., 0., 40., 40.], 12., place(1., 10., 20.));
        let list = clip([0., 0., 50., 75.], 0., place(1., 10., 100.));
        let wanted = [
            ([0., 0., 30., 30.], 0., place(1., 150., 0.), 1., [150., 0., 30., 30.], vec![]),
            ([0., 0., 40., 40.], 6., place(1., 10., 20.), 1., [10., 20., 40., 40.], vec![round]),
            ([0., 0., 30., 30.], 0., place(1., 100., 0.), 0.5, [100., 0., 30., 30.], vec![]),
            ([0., 0., 20., 20.], 0., place(1.5, 195., 0.), 0.5, [195., 0., 30., 30.], vec![]),
        ];
        for (slot, (frame, radius, turn, opacity, seen, clips)) in shown.iter().zip(wanted) {
            assert_eq!((slot.frame, slot.radii, slot.turn, slot.opacity, slot.seen), (frame, [radius; 4], turn, opacity, seen), "{}", slot.name);
            assert_eq!(slot.clips, clips, "{}", slot.name);
        }
        let rows = |shown: &[Slot]| shown[4..].iter().map(|slot| (slot.name.clone(), slot.seen)).collect::<Vec<_>>();
        assert!(shown[4..].iter().all(|slot| slot.clips == [list.clone()]));
        let named = |name: &str, y, height| (name.to_owned(), [10., y, 50., height]);
        assert_eq!(rows(&shown), [named("first", 100., 30.), named("second", 130., 30.), named("third", 160., 15.)]);
        let scroll = crate::page::with_page_snapshot(page, |shown| {
            shown.session.instances().iter().position(|item| item.kind == loom_runtime::layout::tree::Kind::Scroll as u8).unwrap() as u32
        }).unwrap();
        let stepped = crate::page::step(page, Some(&packet(None, Some(scroll))), crate::page::Output::Advance);
        assert_eq!(stepped.state, crate::DONE);
        let scrolled = slots(page);
        assert_eq!(rows(&scrolled), [named("first", 100., 7.), named("second", 107., 30.), named("third", 137., 30.), named("fourth", 167., 8.)]);
        let ids: std::collections::HashSet<_> = scrolled.iter().map(|slot| slot.id).collect();
        assert!(ids.len() == scrolled.len() && scrolled[..7].iter().zip(&shown).all(|(now, before)| now.id == before.id));
        assert!(crate::loom_bridge_free(page));
    }
}
