use crate::session::Input;

#[derive(Clone, Copy)]
pub struct Budget {
    pub action_seconds: Option<f64>,
    pub calls_per_action: i64,
    pub taps_per_second: i64,
    pub pattern_taps: i64,
    pub pattern_seconds: f64,
    pub gap: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tap {
    pub kind: u8,
    pub delay: f64,
    pub after_draw: bool,
}

impl Tap {
    fn new(kind: &str, delay: f64, after_draw: bool) -> Self {
        let kind = match kind {
            "alignment" => 1,
            "levelChange" => 2,
            _ => 0,
        };
        Self {
            kind,
            delay,
            after_draw,
        }
    }
}

#[derive(Default)]
pub struct Gate {
    pub budget: Option<Budget>,
    pub performed: u64,
    pub refused_calls: u64,
    pub refused_taps: u64,
    pub pattern: u64,
    action: u64,
    calls: i64,
    recent: Vec<f64>,
}

impl Budget {
    fn steps(self, value: Input<'_>) -> Vec<Tap> {
        let Input::List(items) = value else {
            return Vec::new();
        };
        let mut steps = Vec::new();
        let (mut at, mut pause) = (0.0_f64, 0.0_f64);
        for item in items {
            let ms = match *item {
                Input::Text(name) => {
                    let delay = if steps.is_empty() {
                        pause
                    } else {
                        (at + pause).max(at + self.gap)
                    };
                    if !(delay <= self.pattern_seconds) || steps.len() as i64 >= self.pattern_taps {
                        break;
                    }
                    steps.push(Tap::new(name, delay, false));
                    at = delay;
                    pause = 0.;
                    continue;
                }
                Input::Int(ms) => ms as f64,
                Input::Double(ms) if ms.is_finite() => ms,
                _ => continue,
            };
            pause += ms.max(0.).min(self.pattern_seconds * 1000.) / 1000.;
        }
        steps
    }
}

impl Gate {
    fn admit(&mut self, budget: Budget, direct: bool, action: u64, age: f64) -> bool {
        let Some(window) = budget.action_seconds else {
            return true;
        };
        if action == 0 || !(direct || (0. ..=window).contains(&age)) {
            self.refused_calls += 1;
            return false;
        }
        if self.action != action {
            self.action = action;
            self.calls = 0;
        }
        if self.calls >= budget.calls_per_action {
            self.refused_calls += 1;
            return false;
        }
        self.calls += 1;
        true
    }

    pub fn play(&mut self, pattern: u64, now: f64) -> bool {
        let Some(budget) = self.budget else {
            return false;
        };
        if pattern != self.pattern {
            return false;
        }
        self.recent
            .retain(|&previous| now >= previous && now - previous < 1.);
        if self.recent.len() as i64 >= budget.taps_per_second {
            self.refused_taps += 1;
            return false;
        }
        self.recent.push(now);
        self.performed += 1;
        true
    }

    pub fn call(
        &mut self,
        direct: bool,
        action: u64,
        age: f64,
        now: f64,
        pattern: bool,
        args: &[Input<'_>],
        mut send: impl FnMut(Tap),
    ) {
        let Some(budget) = self.budget else { return };
        if !pattern {
            if self.admit(budget, direct, action, age) && self.play(self.pattern, now) {
                let kind = match args.first() {
                    Some(Input::Text(s)) => *s,
                    _ => "",
                };
                send(Tap::new(
                    kind,
                    0.,
                    matches!(args.get(1), Some(Input::Text("drawCompleted"))),
                ));
            }
            return;
        }
        let Some(&value) = args.first() else { return };
        let steps = budget.steps(value);
        if steps.is_empty() || !self.admit(budget, direct, action, age) {
            return;
        }
        self.pattern = self.pattern.wrapping_add(1);
        for tap in steps {
            if tap.delay > 0. || self.play(self.pattern, now) {
                send(tap);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Input::*;

    const PLUGIN: Budget = Budget {
        action_seconds: Some(2.),
        calls_per_action: 4,
        taps_per_second: 8,
        pattern_taps: 8,
        pattern_seconds: 1.,
        gap: 0.02,
    };

    #[test]
    fn pattern_steps_are_bounded_and_ordered() {
        let tap = Text("generic");
        let delays = |items: &[Input<'_>]| {
            PLUGIN
                .steps(List(items))
                .iter()
                .map(|tap| tap.delay)
                .collect::<Vec<_>>()
        };
        let long = (0..20).flat_map(|_| [tap, Int(30)]).collect::<Vec<_>>();
        assert_eq!(delays(&long).len(), 8);
        assert_eq!(
            delays(&[tap, Int(600), tap, Int(600), Text("levelChange")]),
            [0., 0.6]
        );
        assert_eq!(
            delays(&[Double(f64::INFINITY), Int(-50), tap, Int(99999), tap]),
            [0., 1.]
        );
        assert!(PLUGIN.steps(tap).is_empty());
        assert_eq!(delays(&[tap, tap, Int(5), tap]), [0., 0.02, 0.04]);
    }

    #[test]
    fn portable_gate_budgets_actions_and_tap_rate() {
        let mut gate = Gate {
            budget: Some(PLUGIN),
            ..Default::default()
        };
        assert!(!gate.admit(PLUGIN, false, 0, 0.));
        assert!(gate.admit(PLUGIN, true, 1, 0.));
        for _ in 1..4 {
            assert!(gate.admit(PLUGIN, true, 1, 0.5));
        }
        assert!(!gate.admit(PLUGIN, true, 1, 0.5));
        assert!(gate.admit(PLUGIN, true, 2, 0.5));
        for i in 0..8 {
            assert!(gate.play(0, i as f64 * 0.01));
        }
        assert!(!gate.play(0, 0.3));
        assert_eq!(gate.refused_taps, 1);
    }

    #[test]
    fn gate_window_follows_the_last_user_action() {
        let mut gate = Gate::default();
        assert!(!gate.admit(PLUGIN, false, 0, 0.));
        assert!(gate.admit(PLUGIN, false, 1, 1.5));
        assert!(!gate.admit(PLUGIN, false, 1, 2.5));
        assert!(gate.admit(PLUGIN, true, 2, 0.));
        for age in [0.1, 0.2, 0.3] {
            assert!(gate.admit(PLUGIN, false, 2, age));
        }
        assert!(!gate.admit(PLUGIN, false, 2, 0.4));
        assert!(gate.admit(PLUGIN, true, 3, 0.));
        assert_eq!(gate.refused_calls, 3);
        let mut rate = Gate {
            budget: Some(PLUGIN),
            ..Default::default()
        };
        for i in 0..8 {
            assert!(rate.play(0, 10. + i as f64 * 0.01));
        }
        assert!(!rate.play(0, 10.5));
        assert!(rate.play(0, 11.001));
        assert_eq!(rate.performed, 9);
    }

    #[test]
    fn rejected_or_empty_patterns_leave_the_scheduled_steps_alive() {
        let mut gate = Gate {
            budget: Some(PLUGIN),
            ..Default::default()
        };
        let steps = [Int(20), Text("alignment")];
        gate.call(true, 1, 0., 0., true, &[List(&steps)], |tap| {
            assert_eq!(tap, Tap::new("alignment", 0.02, false))
        });
        let first = gate.pattern;
        gate.call(false, 1, 3., 3., true, &[List(&steps)], |_| panic!());
        gate.call(true, 2, 0., 3., true, &[List(&[])], |_| panic!());
        assert!(gate.play(first, 3.));
        gate.call(true, 3, 0., 3., true, &[List(&steps)], |_| {});
        assert!(!gate.play(first, 3.1));
        assert!(gate.play(gate.pattern, 3.1));
    }
    fn plugin() -> Gate {
        Gate { budget: Some(PLUGIN), ..Default::default() }
    }

    #[test]
    fn taps_play_their_kind_only_from_a_user_action() {
        let mut gate = plugin();
        gate.call(false, 0, 0., 0., false, &[Text("levelChange")], |_| panic!());
        let mut played = vec![];
        for (at, kind) in [Text("levelChange"), Text("alignment"), Text("unknown"), Null].into_iter().enumerate() {
            gate.call(true, at as u64 + 1, 0., 0., false, &[kind], |tap| played.push(tap));
        }
        assert_eq!(played, [2, 1, 0, 0].map(|kind| Tap { kind, delay: 0., after_draw: false }));
        gate.call(true, 5, 0., 0., false, &[Text("alignment"), Text("drawCompleted")], |tap| played.push(tap));
        assert_eq!(played.last(), Some(&Tap { kind: 1, delay: 0., after_draw: true }));
        let mut gate = plugin();
        let mut played = vec![];
        gate.call(true, 1, 0., 0., false, &[Text("generic")], |tap| played.push(tap.kind));
        gate.call(false, 1, 0., 0., false, &[Text("levelChange")], |tap| played.push(tap.kind));
        assert_eq!(played, [0, 2]);
    }

    #[test]
    fn ten_taps_of_one_action_play_four_and_six_more_actions_fill_the_second() {
        let mut gate = plugin();
        let mut played = 0;
        for _ in 0..10 {
            gate.call(true, 1, 0., 0., false, &[Text("generic")], |_| played += 1);
        }
        assert_eq!((played, gate.refused_calls), (4, 6));
        for action in 2..8 {
            gate.call(true, action, 0., 0., false, &[Text("generic")], |_| played += 1);
        }
        assert_eq!((played, gate.refused_taps), (8, 2));
    }

    #[test]
    fn a_pattern_is_spaced_and_a_new_one_drops_the_steps_of_the_one_it_replaces() {
        let mut gate = plugin();
        let pattern = |gate: &mut Gate, action: u64, steps: &[Input<'_>]| {
            let mut told = vec![];
            gate.call(true, action, 0., 0., true, &[List(steps)], |tap| told.push((tap.kind, (tap.delay * 1000.).round() as i64)));
            (gate.pattern, told)
        };
        let (first, told) = pattern(&mut gate, 1, &[Text("generic"), Int(40), Text("alignment"), Text("levelChange")]);
        assert_eq!((told, gate.performed), (vec![(0, 0), (1, 40), (2, 60)], 1));
        assert!(gate.play(first, 0.) && gate.play(first, 0.));
        let (replaced, told) = pattern(&mut gate, 2, &[Int(30), Text("generic"), Int(500), Text("generic")]);
        assert_eq!(told, [(0, 30), (0, 530)]);
        let (last, told) = pattern(&mut gate, 3, &[Int(10), Text("alignment")]);
        assert_eq!(told, [(1, 10)]);
        assert!(!gate.play(replaced, 0.) && !gate.play(replaced, 0.));
        assert_eq!(gate.performed, 3);
        assert!(gate.play(last, 0.));
    }
}
