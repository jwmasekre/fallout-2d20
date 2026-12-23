//! Something to go on when a slot stays empty: d20 tables of our own.

use crate::Rng;

pub struct Ideas {
    pub key: &'static str,
    pub label: &'static str,
    pub rows: [&'static str; 20],
}

pub const TABLES: &[Ideas] = &[
    Ideas { key: "giver", label: "quest-giver", rows: [
        "a water merchant whose last three caravans never arrived",
        "a ghoul who remembers this place from before the War, and is starting to forget",
        "a teenager who has stolen the settlement's emergency caps to pay for this",
        "a raider who wants out, and can't say so in front of the others",
        "a robot that is still following a two-hundred-year-old work order",
        "a doctor who has run out of everything but bad news",
        "a radio host who has never met a listener in person",
        "a settlement leader who lost the last vote by one",
        "a scribe who isn't supposed to be out here",
        "a retired caravan guard with one good eye and a map",
        "an old couple who each ask in private, and want opposite things",
        "a chem dealer with a sudden conscience",
        "a super mutant who carries the request on a written sign",
        "a prospector who found something and sealed it back up",
        "a preacher whose flock is getting smaller every week",
        "a synth who doesn't know it, or says so",
        "a mechanic who'll only pay in work on your gear",
        "a prisoner, through the bars, with a day left",
        "a trader who bought the job from somebody else and is losing money on it",
        "nobody: a voice on a loop, and a date that was last week",
    ] },
    Ideas { key: "motive", label: "motive", rows: [
        "to keep a promise to someone who is dead",
        "to be the one who brings the lights back on, whatever it takes",
        "to prove that people can't be trusted to govern themselves",
        "to feed their own, and nobody else's",
        "to finish what a grandparent's generation started",
        "to have the thing before a rival does, even if it's useless",
        "to be forgiven",
        "to make the strong weak for once",
        "to find out what's behind the last sealed door",
        "to pay off a debt that changes hands every month",
        "to stop a war by winning it first",
        "to be remembered by name",
        "to get back a home that others live in now",
        "to cure one person, at the cost of many",
        "to bring an old machine its new orders",
        "to have everybody owe them",
        "to scare people into staying together",
        "to turn a profit from both sides",
        "to get out of the wasteland for good",
        "to obey a voice only they can hear",
    ] },
    Ideas { key: "goal", label: "goal", rows: [
        "clear out what has moved into the pumping station",
        "bring back somebody who doesn't want to come",
        "carry a sealed crate across contested ground, unopened",
        "get two families to share one well",
        "find out who is poisoning the brahmin",
        "restart a generator without waking what sleeps beside it",
        "steal back a deed, a key or a flag",
        "hold a bridge until the last cart is over",
        "talk a gang into guarding the road instead of robbing it",
        "map a building nobody has come out of",
        "find a missing patrol, or what's left",
        "take down a transmitter that makes people sick",
        "win a contest that is rigged",
        "escort a witness who has made up half the story",
        "destroy a cache of weapons before either side finds it",
        "get medicine past a quarantine",
        "take the place of a delivery crew for one night",
        "bring down a beast that the locals have started to worship",
        "find the one person who can read the old controls",
        "settle a claim: who owns the land the water is on",
    ] },
    Ideas { key: "place", label: "place", rows: [
        "a drive-in with the film still running",
        "a department store, one floor for each gang",
        "a school whose fallout shelter is locked from the inside",
        "a car wash that a settlement uses as its gate",
        "a dam with one working sluice",
        "a train that stopped between two stations",
        "a museum of the future, as it was imagined",
        "a motel around an empty pool, now an arena",
        "a radio telescope full of nests",
        "a cannery that still labels empty tins",
        "a golf course that hides a vault entrance",
        "a collapsed overpass with houses in the hollow below",
        "a police station with every cell occupied",
        "a greenhouse where the plants have learned to move",
        "a ferry chained to the shore",
        "a church built around an unexploded bomb",
        "an ice rink, used as a cold store",
        "a crashed vertibird with a camp in its shade",
        "a toll plaza where all but one lane is mined",
        "a model home, furnished, in the middle of nothing",
    ] },
    Ideas { key: "twist", label: "twist", rows: [
        "the one who hired you caused the problem",
        "somebody got here first and is waiting to see who comes",
        "the monster is protecting something",
        "the thing you were sent for was never here",
        "the victims did it, together",
        "both sides have been hired by the same person",
        "the target asks for your help, and has a point",
        "the way out is gone",
        "it works, and that's the trouble",
        "one of your allies has been reporting back all along",
        "the reward belongs to somebody else",
        "the enemy is running from something worse",
        "the date on the order is two hundred years old",
        "the hostage is in charge",
        "the settlement knows, and would rather you didn't",
        "the last crew you heard about is still here, changed",
        "it's a test, and somebody is watching",
        "there are two of them",
        "the place isn't abandoned, only quiet",
        "you've been here before, or someone who looks like you has",
    ] },
    Ideas { key: "dilemma", label: "dilemma", rows: [
        "save the people here now, or the many downstream later",
        "tell a hard truth, or leave a lie that keeps the peace",
        "give the machine to those who need it, or those who can run it",
        "let the guilty one go in return for what they know",
        "keep your word to somebody who has lied to you",
        "destroy the cure to stop the weapon it came from",
        "side with the law, which is cruel, or the outlaws, who are worse at it",
        "wake the sleepers into this world, or leave them to dream",
        "share the water and all go short, or choose who leaves",
        "hand over a friend to stop a war",
        "take the pay, or give it to those it was taken from",
        "put a bad leader back, or leave nobody in charge",
        "free a mind that has done terrible things because it was told to",
        "use the enemy's methods once",
        "burn the records, or let everyone read them",
        "let the old enemy settle here, beside those they hurt",
        "finish the job, or go back for the one who fell behind",
        "take the home for yourselves, or let the squatters stay",
        "end a pain that might be cured in a year",
        "leave the door open for those behind you, and for what follows them",
    ] },
    Ideas { key: "complication", label: "complication", rows: [
        "a radstorm closes in",
        "somebody recognizes one of the characters",
        "the floor won't hold",
        "a rival crew arrives with the same job",
        "the power comes back on",
        "a child has followed the party",
        "the only guide is drunk",
        "a patrol makes camp right at the entrance",
        "the key breaks in the lock",
        "the wounded can't be moved",
        "an alarm that nobody knows how to stop",
        "their vehicle, pack animal or boat is gone",
        "two allies refuse to work together",
        "the air is going bad",
        "a trader has sold everyone the same map",
        "the nest is bigger than anybody said",
        "somebody inside is asking for help over the intercom",
        "the bridge back is in use",
        "a holiday: the whole town is out in the street",
        "the ammunition here is all the wrong caliber",
    ] },
    Ideas { key: "reward", label: "reward", rows: [
        "a room of their own, for as long as the place stands",
        "caps, and a price on something they wanted anyway",
        "a favor, in writing, from somebody who keeps their word",
        "a weapon with a name and a history",
        "a working vehicle that needs one more part",
        "first pick from the salvage",
        "a seat at the settlement's table",
        "a companion who has nowhere else to go",
        "the frequency of a radio that somebody always answers",
        "a recipe nobody else knows",
        "a piece of power armor, dented",
        "free ammunition, one box each time they come through",
        "an introduction to a faction that doesn't take visitors",
        "a map with one place crossed out",
        "medicine that isn't for sale",
        "a dog",
        "the deed to a ruin with good walls",
        "a safe road between two places they use",
        "training from somebody who has done it all",
        "their names on the wall",
    ] },
];

pub fn table(key: &str) -> Option<&'static Ideas> {
    TABLES.iter().find(|t| t.key == key)
}

/// One of the table's ideas, other than `not` (what they have now).
pub fn roll(key: &str, rng: &mut Rng, not: &str) -> Option<&'static str> {
    let left: Vec<&'static str> = table(key)?.rows.iter().copied().filter(|r| *r != not).collect();
    Some(left[rng.below(left.len() as u32) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolls_never_repeat_the_last_one() {
        let mut rng = Rng::new(7);
        for t in TABLES {
            let mut last = "";
            for _ in 0..100 {
                let r = roll(t.key, &mut rng, last).unwrap();
                assert_ne!(r, last);
                last = r;
            }
            let mut rows = t.rows.to_vec();
            rows.sort();
            rows.dedup();
            assert_eq!(rows.len(), 20, "{}", t.key);
        }
        assert!(roll("nothing", &mut rng, "").is_none());
    }
}
