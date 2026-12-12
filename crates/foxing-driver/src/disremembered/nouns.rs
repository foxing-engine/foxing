//! D41: things a room's text names can be read.
//!
//! The cohort of 11-16 paid a quarter of a message each for "There is no X here to
//! speak of" on the Chart Room's maps, the Pneumatic Room's canisters, the Reserve's
//! list and the Swollen Drawers' drawers. A room that names a thing answers `read`
//! for it: a line each, the wing's and the Stacks' first. Nothing here pays or opens
//! anything; the lines say only what is so elsewhere in the world.

use super::{plain_str, ROOM};
use crate::world::World;
use foxing_registry::Outcome;
use foxing_store::EntityId;
use serde_json::json;

/// `(room key, the words that name the thing, what reading it gives)`. `{you}` is
/// the reader's name.
const NOUNS: &[(&str, &[&str], &str)] = &[
    (
        "tube-room",
        &["canister", "canisters", "tube", "tubes", "message", "brass"],
        "You take a canister out of the nearest tube before it can go on. The paper inside is in your hand, the hand you write in, and it says: \"{you}: you will have forgotten sending this. It is still true. Go down.\" There is no date. The canister is warm, and the tube takes it back from you with a thump, and it goes on to whoever it was really for.",
    ),
    (
        "chart-room",
        &["map", "maps", "chart", "charts", "drawer", "drawers"],
        "The top drawer slides out flat. The map of this room has you in it, a little behind where you are, and the ink is wet. Under it is a map of the floors below the Undertow drawn as if they were dry: thirteen rooms, a light well with a small star in it, and at the bottom a closet with nothing drawn in it but a flame. Under that, one sheet almost blank, a road going off its edge, lettered THE ASHEN WASTES in a hand that pressed too hard. The hand that drew them is redrawing; none of these will be right tomorrow.",
    ),
    (
        "reserve",
        &["list", "title", "titles", "book", "books", "counter"],
        "The list is typed, with corrections in pencil. \"{you}: A First Hour.\" \"What {you} Fed, and What It Was Called After.\" \"Rooms Dug by {you}, with Their Present Condition.\" \"{you}, Fallen: A Concordance.\" \"What {you} Had Forgotten by Morning (in several volumes).\" Each has a shelf mark, and each shelf mark is struck through and marked REQUESTED. Somebody is reading you already. The books are asked for at the counter, and nobody is at the counter.",
    ),
    (
        "deep-reserve",
        &["entry", "catalogue", "catalog", "card", "ledger"],
        "The cataloguer does not cover the page. Your entry is a card like any other: {you}; where you came in; what you hold, to the point; and under USE, where every other card has a word, a blank. It has left the pen on the blank. It is waiting to see what you are for.",
    ),
    (
        "wing-catalogue",
        &["drawer", "drawers", "card", "cards", "floor", "felt"],
        "You get a thumbnail under one card and lift it off the felt of the others. The ink has gone the brown of weak tea, and it is a catalogue card still: a title you nearly know, a shelf mark, and stamped across it in violet, WITHDRAWN TO THE LOWEST SHELF. KEEP WET. The next card says the same of another book. So do the ten after it. Whoever went down with the water took the catalogue's best things with them, and filed the fact.",
    ),
    (
        "wing-pool",
        &["book", "books", "lamp", "lamps", "table", "tables", "pool"],
        "You turn one of the floating books face up. The pages have kept their words and let go of their order: it reads as well from the back. A small face comes up under it, reads two lines over your thumb with one eye and two with the other, and goes down again. It had been enjoying that one.",
    ),
    (
        "wing-kelp",
        &[
            "spine", "spines", "title", "titles", "book", "books", "kelp", "weed", "shelving",
            "shelves", "shelf", "strap", "straps",
        ],
        "You part the straps. The spines are all there, shut hard as mussels, and the kelp has grown over the gilt of each title in the shape of the letters, so that it reads them out when the water moves it: TIDES, A TABLE. ON THE KEEPING OF STARFISH IN SMALL JARS. THE SEWER BOARD: MINUTES. The last is a gap where a book was taken, lately; the weed has not learned what to say there yet.",
    ),
    (
        "wing-drip",
        &["portrait", "portraits", "face", "faces", "frame", "frames", "saucer", "saucers"],
        "Each frame has a brass plate, and the plates have lasted where the faces did not: Keeper of the Lowest Shelf. Chairman, Municipal Sewer Board. The Night Reader, by subscription. Under that last one somebody has scratched into the brass with a pin: asked to be painted with the jar, and was refused. The saucers under them are full of faces.",
    ),
    (
        "wing-binder",
        &["type", "trough", "pool", "tidepool", "folder", "folders", "press", "pots"],
        "The brass type on the floor of the pool is still set, a line of it, locked in its stick and read backwards as type is: IT WILL NOT BURN DRY. The binder was setting a label for a book's box when the water came, and the water has kept the job standing. The anemone has its foot on the full stop.",
    ),
    (
        "wing-scriptorium",
        &["desk", "desks", "inkwell", "inkwells", "stool", "stools", "newt", "newts"],
        "Each desk has a name cut into its lip where a wrist would rest, and none of the names is a newt's. The inkwell at the nearest is full to the brim with something that is mostly pond. The newt in it lets you look, then puts its foot in the ink and goes back to the page it was on, which is yours to read if you ask for the footprints.",
    ),
    (
        "wing-scriptorium",
        &["manuscript", "manuscripts", "page", "pages", "footprint", "footprints", "desk", "desks", "inkwell"],
        "The footprints are very nearly letters, and on one page, where a newt has walked the same line for years, they are letters: when the vault clicks the water has gone. You read it twice. It is the only true sentence in the room, and the newt that wrote it is watching you from the inkwell to see whether you are going to spoil it.",
    ),
    (
        "wing-long",
        &["minute", "minutes", "book", "agenda", "table", "limpet", "limpets", "cloth"],
        "The minute book is pulp, but the agenda under the limpets is card, and holds. Item 1, apologies: the Night Reader. Item 2: the damp. Item 3: the request of the Sewer Board for the return of its key. Item 4: the thing in the light well, which the Docent undertook would stay small. Item 5: any other business. Beside item 5, in pencil, in a hurry: the water.",
    ),
    (
        "wing-sump",
        &["stair", "stairs", "water", "wall", "walls"],
        "The stair is cut with the same dates the Clocktower's stair has, running the other way, and the last one above the water is tomorrow's. You count nine steps down before the black takes them. Something has worn the middle of each step hollow going down, and not coming up.",
    ),
    // R252, the batch of 11-17: the Stacks' ground floor and the Clocktower.
    (
        "archive",
        &["ledger", "ledgers", "shelf", "shelves", "book", "books", "ink", "page", "pages"],
        "You take a ledger down and open it flat. The first line holds for as long as you look at it: \"{you}, admitted.\" Then the ink lifts, a word at a time, and goes up past your face to the rafters, where a good deal of ink is already going round. What is left on the page is the ruling and one pencil note in the margin that ink cannot lift: told upstairs, not struck.",
    ),
    (
        "archive",
        &["stair", "stairs", "mezzanine", "rafters", "rafter"],
        "The iron stair has a plate on its first riser, and the plate is not ink, so it stays: READING ROOMS. CREATURES ARE TOLD HERE AND NOT STRUCK. Someone has scratched under it with a key: they listen better than they look.",
    ),
    (
        "lantern-row",
        &["lantern", "lanterns", "hook", "hooks", "row", "glass", "tag", "tags"],
        "Each lantern has a tag wired to its hook, and each tag has a column of dates in it, every one in a different hand, the newest still tacky. The nearest tag's last line is today's and the hand is yours. The lantern lights while you read and is dark again before you have let the tag go.",
    ),
    (
        "clocktower",
        &["clock", "clocks", "face", "faces", "hour", "hours", "dial", "dials"],
        "North says a quarter past four. East says noon, or midnight. South has lost its small hand and says only that it is ten to something. West is the nearest to right and is wrong by the length of your visit so far, which it was a moment ago as well.",
    ),
    (
        "clocktower",
        &["works", "work", "spring", "gear", "gears", "wheel", "wheels", "stair", "stairs", "date", "dates"],
        "The works are stopped and not run down: the spring is tight, the wheels are clean, and a little brass plate on the frame says WOUND, with a date under it that is today's. The stair round the works is cut with dates on every tread, going up in order, and the top one that can be read is yesterday's.",
    ),
    (
        "overdue-desk",
        &["ledger", "fine", "fines", "column", "book", "desk"],
        "The column is in one hand and it is patient. Most lines are names you do not know and sums that have been carried so often that the carrying is most of the sum. Near the foot: \"{you}: one memory, borrowed at the door, not yet returned. Accruing.\" The line under it is being written as you read, and the pen is not in the room.",
    ),
    (
        "overdue-desk",
        &["nobody", "nobody's"],
        "It takes some finding, because it is not under N: it is the first line in the book, above the ruled margin, in a hand older than the column. \"Nobody: every book in the Dark Reading Room, nightly. Returned unread, each morning, to the minute. Owing: one lamp, unlit, issued at the door and never used.\" The sum beside it has never been carried, because it has never changed.",
    ),
    (
        "overdue-desk",
        &["bell"],
        "The bell is engraved round its rim, small, where a hand would cover it: RING FOR ATTENTION. Under that, smaller: ATTENTION IS ALSO DUE. It rings while you are reading it, and the fines go up.",
    ),
    (
        "bindery",
        &["press", "presses", "book", "binding", "spine", "glue", "pot", "pots", "page", "pages"],
        "What is in the press has a spine and boards and no pages you would call pages: they are stitched in as signatures and they are warm. The title is blocked on the spine in gold that has not set, and it reads \"{you}\" for as long as you look straight at it, and something longer when you look away.",
    ),
    (
        "bindery",
        &["guillotine", "blade", "trimmings", "trimming"],
        "The guillotine's bed is ruled in inches down one side and in years down the other. The trimmings in the bin under it are margins: clean strips, every one of them blank, with the places where something was written cut exactly away.",
    ),
    (
        "restoration",
        &["book", "page", "pages", "fiber", "fibre", "tissue", "bench"],
        "The page under the tissue is a room's description, and you know the room: you came through it to get here. Half of it has been mended back, fiber by fiber, and reads as it read when you stood there. The other half is the paler paper of the patch, with the words not yet laid in. A fiber moves while you watch, and one more word is so.",
    ),
    (
        "restoration",
        &["tweezers", "brush", "brushes", "hands", "hand"],
        "The tweezers lift, set down a fiber, and lift again, at the pace of someone who is not being paid by the hour. There is a card propped against the brush jar, printed: WORK IN PROGRESS. PLEASE DO NOT REMEMBER THE BENCH. Under it in pencil: a room that is visited keeps better. Thank you.",
    ),
    (
        "lost-things",
        &["tag", "name", "nametag", "label"],
        "The name tag says {you}, in the lettering the Docent's desk uses, and has a pin through it that has never been through cloth. On the back, in pencil: \"Handed in. Finder did not leave a name.\"",
    ),
    (
        "lost-things",
        &["umbrella", "umbrellas", "glove", "gloves", "spectacles", "shoe", "shelf", "shelves", "ticket", "tickets"],
        "Every thing on the shelves has a ticket tied to it, with FOUND and a place, and a line for CLAIMED BY that is blank on all of them. The umbrellas were found in the Fogbank. The single shoe was found on a stair. The spectacles were found, the ticket says, on someone, who did not want them back.",
    ),
    (
        "ossuary",
        &["niche", "niches", "rock", "wall", "walls", "dust", "tally", "sill", "mark", "number", "numbers", "stroke", "strokes"],
        "Each niche has a number cut over it and nothing in it, and no dust in it either, which in this building is the stranger thing. There is one mark in the whole room, on the sill of the nearest niche: a tally, four strokes and a bar, very fresh, and a sixth stroke begun.",
    ),
    // R252, the batch of 11-19: where a first hour goes, and the Reading Rooms.
    (
        "fogbank",
        &["fog", "path", "stone", "stones"],
        "You crouch and read the path, since the fog will not be read. The stone is worn in two lines: one goes in from the Threshold and comes back, many times over; the other goes in and stops. Between them somebody has scratched, small, with a nail: THEY HOLD WHAT THEY TOOK. HIT THE ONE THAT TOOK YOURS.",
    ),
    (
        "shallows",
        &["water", "sand", "surface", "reflection"],
        "The water is still enough to read, and what is written on it is the sky, which here is one moon and no stars. Under that, in the sand, a line of small prints goes out from the edge and does not come back. They are your size. You check: you have not been out there. Not yet, or not that you hold.",
    ),
    (
        "lamplighters-lane",
        &["ladder", "ladders", "post", "posts", "lamp", "lamps"],
        "The nearest ladder has a tag wired to its top rung: PROPERTY OF THE LAMPLIGHTER. BACK DIRECTLY. The tag is brown at the edges. On the post behind it, in fresh chalk, today's tally: every lamp in the lane, lit, and a tick beside each. Somebody still does it. You have never met them and you are standing in their work.",
    ),
    (
        "orchard-wall",
        &["wall", "windfall", "windfalls", "fruit", "grass", "stone", "stones"],
        "One stone in the wall is cut, where the rest are only stacked: THIS WALL KEEPS NOTHING IN. Below it the windfalls lie in the grass where they dropped, green and hard, each with one small bite out of it, as if something keeps hoping. The moths work them over anyway. A moth is the mildest thing here that will give you something to remember.",
    ),
    (
        "orchard",
        &["tree", "trees", "fruit", "label", "labels", "branch", "branches", "row", "rows"],
        "Every tree has a zinc label on a wire, and every label is an hour: A QUARTER PAST, THE ONE BEFORE DINNER, THE LAST OF THE LIGHT. The fruit under each is that hour, nearly. You hold one and it is warm on the side that faced the afternoon. It does not come off the branch. What falls on its own can be picked up; the rest is not ready and has not been for a long time.",
    ),
    (
        "midden",
        &["heap", "pile", "rags", "keys", "names", "verse"],
        "You turn the top of the heap over with your foot. A key to a door that has been bricked up. A name on a luggage label, not yours, you think. Rags, a great many, which is most of what forgetting leaves and the one thing here worth a maker's while (`gather`). The heap keeps a handful of each plain thing and the rest rots down into it; what lives in it sorts the rest, and has opinions about where things go.",
    ),
    (
        "mezzanine",
        &["card", "newel", "post", "notice", "stair"],
        "The card on the newel post, in a librarian's capitals: READING ROOMS. NOTHING HERE IS STRUCK TO ANY PURPOSE; IT IS TOLD. TELL A CREATURE OF A FIGHT YOU STILL REMEMBER, NAMING WHAT YOU FOUGHT, A DOZEN WORDS OR MORE (`story <creature> \"...\"`). NEW WORDS LAND HARDER. EVERY TELLING DRAWS A BLOW BACK. THE LAMPMOTHS ARE KINDEST; BEGIN THERE. Under it, in pencil: nothing asks your level at this stair. And under that, in another pencil: these rooms are sized for a name of about level fifty. A name far past that earns little here, and is welcome to the lamps all the same.",
    ),
    (
        "proof-room",
        &["proof", "proofs", "galley", "galleys", "pencil", "wall", "walls", "marks"],
        "The nearest galley is a fight, set in type, and somebody's: \"I hit it and it hit me and I hit it and it hit me.\" Every second \"hit\" is ringed in pencil with a line out to the margin, and in the margin, each time, pressed harder: rep. rep. REP. At the foot, initialed: a word said twice is a mark, and my marks land. Say it another way.",
    ),
    (
        "lamp-table",
        &["lamp", "table", "shade", "moth", "moths", "wings"],
        "Under the green shade the table is scored with small neat lines, tens of them, each the length of a moth. Beside the newest somebody has written what it was: THE ONE I NEARLY LOST. A lampmoth takes that kind and no other, a fight you only just came through (`remember <chunk> lampmoth`), keeps it warm under its wings while the lamp burns, and leaves you one that lasts.",
    ),
    (
        "returns-cage",
        &["trolley", "trolleys", "book", "books", "slip", "cage", "wire"],
        "Every book on the trolleys has a date slip in the back, and every slip says the same thing in a different hand: DUE BACK ELSEWHERE. You open one at random. It is a guide to the Reading Rooms, and the page it falls open at is this room, with a note in the margin: if one takes your elbow, go where it shows you. The fight is over and you kept what you had.",
    ),
    // X6, 11-20: the courthouse.
    (
        "lost-steps",
        &["list", "board", "crier"],
        "The List is one sheet, pinned at the corners, ruled by hand. What is on it today the room tells you when you `look`; `docket` reads the whole Docket from anywhere. At the foot, printed: CASES ARE CALLED IN THE ORDER RECEIVED, EXCEPT AS OTHERWISE. The Crier of the List stands beside it with a handbell and a coat that rustles. It cries a case once, when the Court sits on it, and has been known to practice under its breath.",
    ),
    (
        "court-of-lethe",
        &["docket", "glass", "case"],
        "The Docket under glass: every case the Court still remembers, in the Clerk's hand, the oldest gone the color of the paper. The glass is to keep fingers off it and does. `docket` reads it from anywhere, and `docket <n>` reads one case whole; a ruling that is read is kept two weeks more, and one that nobody reads fades off the sheet and binds nobody.",
    ),
    (
        "court-of-lethe",
        &["dock", "water", "channel", "bench", "tables", "table", "files", "cup"],
        "The dock is a railed square with a worn place where hands go. From it you can see the Realm's Attorney's table, where the files are stacked by weight; the Semi-Public Defender's, where forty files share one ribbon and the cup has a skin on it; and, over the water, the bench, which is higher than it needs to be and lit from somewhere behind. The water in the channel moves, slowly, from the bench's side to yours. Things said from over there arrive a little late.",
    ),
    (
        "lost-steps",
        &["clock", "hand"],
        "The clock has one hand and no numbers. You watch it and it does not move, and then you look away and back and it has. It is not telling the hour. It is telling you how long you have been in this hall, and it is a little ahead.",
    ),
    (
        "lost-steps",
        &["bench", "benches", "carving", "carvings"],
        "Initials. Tallies in fives, one of them running the whole length of a bench and onto the next. STILL HERE. A date, and under it the same date in a shakier hand. One careful drawing of a small door. And, cut deep by somebody with a proper knife: THE FORM YOU WANT IS THE ONE THEY DO NOT KEEP.",
    ),
    (
        "filing-window",
        &["card", "hours", "cards", "pigeonholes", "forms", "window", "grille", "shutter", "clerk", "stamps", "pencil", "note", "writing"],
        "The card of hours has been corrected in three inks and each correction corrects the last. What can be made out: the window is open when it is open. The second card says FORMS NOT KEPT AT THIS WINDOW ARE KEPT ELSEWHERE, and somebody waiting has added in pencil: the Crier has them, in the Hall, in its coat. The pigeonholes behind the grille are numbered 7-B, 12, 3 (pink), 40-A and 9, and every one of them is empty, and dusted.",
    ),
    (
        "court-of-lethe",
        &["jury", "box", "jury box", "seats", "rail"],
        "Twelve seats in two rows behind a rail. The cushions are dented as if by a jury that rose a moment ago and has not been back for years. The card on the rail says RESERVED. On the back of the card, where you are plainly not meant to look, a seating plan in pencil: eleven blanks, and in the twelfth place a single M, gone over several times.",
    ),
    (
        "court-of-lethe",
        &["door", "robing", "robing room"],
        "The door behind the bench is across the water and you read it from here: ROBING. A slate hangs on it of the kind a doctor's door has. Chalked on it: SITTING, rubbed out; NOT SITTING, rubbed out; and under both, left standing, the last thing the Court said from the bench, which the slate keeps until the next one. Today it reads: \"Where was I.\"",
    ),
    (
        "court-of-lethe",
        &["notice", "notices", "inkpot", "bailiff", "bar"],
        "The third hand on the notice is the Bailiff's: NOTHING IS STRUCK IN THIS ROOM BUT THE RECORD. The inkpot at its belt has a brass cap on a chain and a crust of blue-black round the neck. Whoever raises a hand in here leaves with something written on them, in a round clerk's hand, that the Bailiff thought suited. It does not wash off. Nobody has yet found what does.",
    ),
    (
        "cells-of-record",
        &["evidence", "door", "locker", "wheel", "padlocks", "hasp"],
        "EVIDENCE, in stencil, on steel. Three padlocks: one brass, one iron, one of some grey metal that is cold from a foot away. The wheel does not turn. A docket in a frame beside the door lists what is inside by case number, and every line has been blacked out by the Censor's Office, except the last, which says only: AND THE OTHER THING. Something behind the door shifts its weight. It is waiting for a case that needs it.",
    ),
    (
        "cells-of-record",
        &["alcove", "alcoves", "shelf", "shelves", "ticket", "tickets"],
        "Each alcove has a shelf, a ticket on a string, and bars you could put an arm through. What the Court strikes is kept here under its case number: a name it took off a thing, a line it cut from a wall. They keep as long as the ruling is remembered. When nobody reads the ruling the alcove is swept, and whatever was struck is simply gone, which is not the same as being given back.",
    ),
    (
        "appeal-stair",
        &["door", "plate", "knocker", "keyhole", "appeals"],
        "You get down on your knees to read it, which is the point. APPEALS, on a brass plate the size of a playing card. The knocker is a tiny hand holding a tinier gavel. Through the keyhole: a light, a long way off, and a draught that smells of beeswax. The door is locked. It is the right size for a supplicant and for nothing else, and whoever is let through will go through on their knees and be glad of it.",
    ),
    // R252 (11-20): the Trail's unread rooms and the first of the lower Stacks.
    (
        "trail-stile",
        &["step", "stile", "wall", "dip"],
        "The top step is worn to a dip the width of one person standing still. Cut into the riser under it, small, by many hands and a good many knives: initials, and under each a number. The numbers are how long they stood here looking back. Nobody has put down less than a minute. The newest cut has no number yet, and the knife marks are pale.",
    ),
    (
        "trail-meadow",
        &["butterflies", "butterfly", "envelopes", "grass", "wings"],
        "One lands on your wrist and stays long enough to be read. The wings are an envelope: a stamp in one corner with the head worn off, a postmark from a town with your street in it, and an address in a hand you know, to a name you have not gone by in years. It lifts off before you get to the back flap, where the sender would be.",
    ),
    (
        "trail-picnic",
        &["basket", "blanket", "plates", "cups", "note", "tea"],
        "Under the basket's lid, pinned to the wicker with a hatpin, a note in pencil: BACK IN A MINUTE. DO START. The pencil has been gone over more than once, each time by a firmer hand, as if the minute needed renewing. Four napkins, one unfolded. The used cup has a ring of tea in it that has not dried, and you understand that it is not going to.",
    ),
    (
        "trail-hollow-way",
        &["roots", "bank", "banks", "pebble", "lane"],
        "The roots in the bank have been tied, here and there, into knots that roots do not make: a reef knot, a bowline, one nobody taught you. Under each a flat stone is wedged with a day scratched on it, and no year. They are the days somebody meant to come back this way. The pebbles that come down the bank come from above the newest one.",
    ),
    (
        "trail-hush",
        &["moss", "birds", "beaks", "dell"],
        "The moss on the left bank grows in lines, and the lines are words, soft and green and a finger deep: everything that has been shouted here, set down as it left. The newest is still pale. You cannot make out whose each one was, only that they were loud, and where the moss has them going: uphill, toward the bench.",
    ),
    (
        "trail-bog",
        &["tussocks", "tussock", "stones", "post", "flat"],
        "A post leans at the edge with a board nailed to it, the paint gone to rust: SHORT CUT, and under that, in a later and smaller hand, IF YOU DO NOT STOP TO READ THIS. The nearest tussock has a boot print in it, filling. The second has two. Past the third there are none, which is either good news or the other kind.",
    ),
    (
        "lower-stacks",
        &["spines", "spine", "shelves", "books", "ladders", "ladder", "rails"],
        "You take one down. The spine is blank and so is the cover; the first page has a name on it, crossed through, and under it another, crossed through, and so on down the page to the last, which is not crossed through and is not anyone you know. The rest of the book is in a neat hand and stops in the middle of a sentence. On the ladder's top rung somebody has chalked a shelf mark, and the ladder is on its way there now without you.",
    ),
    (
        "catalogue",
        &["drawers", "drawer", "cards", "card", "catalogue", "catalog"],
        "The drawer that opens is three along from the one you meant. The card on top is typed, with one correction in ink: a name, then SEE under it, then another name, which has its own card somewhere that says SEE and gives the first. Somebody has pencilled in the corner: both of these were the same person and neither of them is here.",
    ),
    (
        "periodicals",
        &["newspapers", "newspaper", "papers", "headlines", "headline", "stamp"],
        "The volume on the table is open at tomorrow. The headline is about the weather in a room you have not walked yet, and it is right about the fog. Across the column the stamp has come down in violet: RECEIVED, and a date some years off. The ink of the stamp is dry. The ink of the headline comes off on your thumb.",
    ),
    (
        "dumbwaiter",
        &["box", "shaft", "rope", "slip", "hatch"],
        "The box stops at your floor without being asked. Inside: a call slip, filled in, in your hand, for a book you have not thought of yet. The shelf mark on it is a real one. The slip is dated the day after you forget what you came down here for, and the box waits a moment, politely, and goes on up with it.",
    ),
    (
        "carrels",
        &["chair", "chairs", "light", "lights", "carrel", "desk"],
        "The reading light in the nearest carrel is on and warm. On the desk, scratched with a pin where a bored hand would scratch: a tally, five-barred, row on row, and beside the last row the words NEXT ONE OVER. The chair's worn shape is nobody's in particular. You sit, to see, and the light in the next carrel comes on.",
    ),
    // R252, a batch of what D41 left: the Stacks' deep rooms and the Wilds' two last.
    // Each says only what its own room and its neighbors already say.
    (
        "stairwell",
        &["door", "doors", "landing", "landings", "brick", "bricks", "stair", "stairs", "step", "steps", "mortar"],
        "You stop at a landing and put a hand to its door. The bricks are on the far side, laid from there, and the mortar has been struck flush and neat, the way a mason leaves the face that will be looked at. Whoever walled these up did not mean them to be seen from the stair. The treads go on down to the water, and nothing on the way opens but the way.",
    ),
    (
        "cistern",
        &["echo", "echoes", "water", "sound", "sounds", "ceiling", "hall", "dark"],
        "You say your name at the water. It comes back as you said it, and then again, a little lower and from further in, as somebody would say it who had heard it only the once. The second voice gets the end of it wrong. The water is at your waist and does not move when you do; what stands in it stands very still, until it does not.",
    ),
    (
        "undertow",
        &["current", "water", "light", "surface", "sand", "shape", "shapes"],
        "The current has a direction and keeps it: down, under the floor, toward the wing the water took. Hold a hand in it and it takes the warmth and gives nothing back. The light is the Shallows' light, green by the time it gets here, and by it you can make out the shapes on the sand: long, face down, patient. They are what stands up, up there. Here they are resting.",
    ),
    (
        "gallery",
        &["portrait", "portraits", "frame", "frames", "hook", "hooks", "picture", "pictures", "canvas", "wall", "face", "faces"],
        "You turn one a hand's width from the wall, as far as its wire allows. The back of the canvas has a name in pencil, rubbed at with a thumb until it is only where a name was. The frame is dusted, the hook is bright and new, and the wall behind is paler where the picture has always hung this way round. You let go and it swings back to the wall by itself, like a door that knows which way it shuts. Further down the hall, one frame is not quite full.",
    ),
    (
        "oubliette",
        &["tally", "tallies", "mark", "marks", "wall", "walls", "rope", "pit", "count"],
        "The marks go round the wall in fives, gate and bar, gate and bar, at the height of a hand held out. A long way round they stop being fives: sixes, a seven, a row of strokes with no bar at all, and then bare stone, where whoever it was went on standing here and no longer counted. The rope you came down is the only thing in the pit that is not the Keeper's, and the Keeper has noticed that. Under the last mark, in another hand and cut deeper: THIS IS THE BOTTOM OF THE DRY PART. THERE IS A WING UNDER THE WATER. THE UNDERTOW KNOWS THE WAY DOWN.",
    ),
    // R252, the batch of 12-10 by day: the Dark Reading Room, the Stair of Indices
    // and the rooms past it, and the Namery. (The Book Nobody Is Reading is `study`'s
    // and the plaque's; the Register of Names is the Namery's own book.)
    (
        "dark-reading-room",
        &["lamp", "lamps", "shade", "shades"],
        "The lamp at the nearest place has a green shade and a brass chain, and the bead on the end of the chain is still in its twist of paper. You pull it. Nothing lights, and the print on the open page under it is no less clear than it was.",
    ),
    (
        "dark-reading-room",
        &["table", "tables", "chair", "chairs"],
        "The chair at the nearest place is pushed back the width of somebody standing up, and so is the next, and the next, all down the table, each by the same width. None of them has been pushed in again.",
    ),
    (
        "index-stair",
        &["step", "steps", "stair", "stairs", "letter", "letters", "index", "indices"],
        "The letters are cut into the risers, beginning at your foot with the first of them. After Z the stair goes on, AA and AB and then letters you were never taught, cut by the same chisel and as worn. Each riser has an entry under its letter, the way an index does, and every one you stoop to read says the same thing in the same hand: see below.",
    ),
    (
        "acid-room",
        &["page", "pages", "paper", "book", "books", "shelf", "shelves"],
        "You take down the nearest book and it opens where it has been opened before. The page is the color of tea at its edges and going that way toward the middle while you hold it, and a line you have just read is harder to read the second time. Your thumb has left a print browner than the page. Under the shelf you took it from, something pale lets go a little, and takes hold again.",
    ),
    (
        "censor-office",
        &["stamp", "wastebasket", "basket", "desk", "lamp", "chair"],
        "The stamp is the size of a hand and heavier than it should be. Its face reads, backward, STRUCK, with a ruled space under it for a reason, which is clean: no reason has ever been inked. The wastebasket is full of strips, the middles of sentences cut out neat, each one still good and none of them saying whose it was. The pad is wet, and the chair is warm.",
    ),
    (
        "pulp-sump",
        &["slurry", "pulp", "sump", "water", "sentence", "sentences", "book", "books"],
        "You lift a handful and let it run through your fingers. Most of it is gray and was never anything. What stays in your palm is four words still holding to one another, \"was returned in good\", and then those let go as well. Under the surface, something turns toward where your hand went in.",
    ),
    (
        "the-leak",
        &["water", "wall", "sheet", "leak", "shelf", "shelves", "book", "books"],
        "The water comes down the wall without a sound. The shelves beside it have swollen until no book on them can be drawn out, and the spines have split along their titles, so that every title now reads as two shorter ones. You try one anyway. It does not come, and behind it, in the wet, something draws further back.",
    ),
    (
        "strongroom",
        &["book", "books", "name", "names", "shelf", "shelves", "door"],
        "The first book you open has a stranger's name in the front, in pencil, pressed hard: the hand of someone who meant it. The second has two names, the first struck through. The third opens at {you}, in the hand you write in, over a date stamp too faint to read. You do not remember borrowing it. It is a good book, as far as you get. The steel door has no lock on this side and never had.",
    ),
    (
        "namery",
        &["pigeonhole", "pigeonholes", "hole", "holes", "slip", "slips"],
        "You draw a slip from a pigeonhole at the height of your eye. It has one name on it in brown ink and nothing else, and the name is not yours and not anyone's you have met: it is for a creature that has not yet done the thing that earns it. You put it back, and it goes in more easily than it came out. The hole beside it is empty, with dust in it the shape of a slip.",
    ),
    // R252, the batch of 12-11: four of the wing's rooms, for the things their text
    // names that the tide's own reads (`tide.rs`: the slate, the grate, the gauge,
    // the ledger, the mosaic, the book) do not take.
    (
        "wing-wrack",
        &["weed", "cork", "line", "wrack", "wall"],
        "You follow the line along the wall with a finger: weed, a cork, a book-board swollen to twice its thickness with the cloth gone from it. Under your finger everything gives a little when pressed. Above it the plaster is only damp, and you can find no older line in it higher than this one.",
    ),
    (
        "wing-sluice",
        &["beard", "weed", "ticket", "tickets", "channel", "walkway"],
        "You crouch where the channel meets the bars and pick through what the water left. Weed, a cork, a shelf-ticket gone soft with its class mark still on it, half a pencil. None of it is whole and none of it is worth carrying. The walkway under your knees is slick, and the channel is running the other way from when you came in.",
    ),
    (
        "wing-vault",
        &["barnacle", "barnacles", "lock", "locks", "crust", "door"],
        "You rub a brass plate with your thumb until a name comes up, and a number after it. The lock that goes with it is somewhere inside a white crust the width of your hand. You press the crust and it does not give. A barnacle by your thumb shuts with a click, and then, since one has started it, so do the rest.",
    ),
    (
        "wing-shelf",
        &["stone", "scorch", "wall", "walls", "corner", "corners"],
        "The scorch on the stone above the shelf is the shape of a flame as a child draws one, and your fingers come away clean: it is in the rock and not on it. Water runs down the wall beside it and parts around the mark. The shelf is dry, and so cold that it is a moment before you know it is not wet.",
    ),
    // R252, the batch of 12-11, the second: three of the Conclave's rooms for what `conclave.rs` does
    // not read already (it has the ticket machine, the order paper and the mace,
    // the statute on the desks, the Book, the Roll, the Tally, the robing cards).
    (
        "session-benches",
        &["robe", "robes", "seat", "seats"],
        "The robe on the nearest seat is folded the way a robe is folded by someone who means to come back for it, and there is no dust on it. You do not unfold it. The seat under it is cold, and the next one along, and the next.",
    ),
    (
        "session-benches",
        &["clock", "carpet"],
        "The clock on the table at the bottom of the well has one hour on its face and one hand, which is in no hurry toward it. The green carpet around the table shows no path worn to it from any bench.",
    ),
    (
        "division-lobby",
        &["door", "doors", "aye", "paint", "gold"],
        "You try AYE and then NO, and it is the same handle twice: behind the paint they are one leaf, and it opens on one passage. The gold on both words is fresh, and was put on by one brush.",
    ),
    (
        "engrossing-room",
        &["pen", "pens"],
        "The pen beside the nearest page is warm. While you look away it is taken up from the next stool along, and when you look back the line is a word longer and the pen is somewhere down the row.",
    ),
    (
        "engrossing-room",
        &["stool", "stools", "lamp", "lamps"],
        "The stool at the nearest desk is higher than your knee and worn to a shine. The lamp over it is turned so low that the page is read by its own wet ink.",
    ),
    // R252, 12-11, the third: the Kept House. (Watch 81: the Back Bedroom's quilt
    // and basket both answered "Nothing more is written of".) The hall's book is
    // the house's own code and is asked first.
    (
        "kept-hall",
        &["hook", "hooks", "coat hooks", "coat", "coats", "seventh hook"],
        "Seven hooks, and a name inked on a card under six of them. The seventh card is blank and has been wiped clean so often that it is thinner than the others. Whatever hangs there is dry by morning.",
    ),
    (
        "kept-hall",
        &["rug", "hem", "stairs", "stair"],
        "The rug's mended hem is in a thread a shade too bright, and done in stitches too small to have been hurried. The stairs take the weight of a foot on the third step with a word of their own, and everyone in the house knows who is coming down by which word.",
    ),
    (
        "kept-parlour",
        &["clock", "clocks", "mantel", "four clocks"],
        "Four clocks. One says ten past, one says twenty to, one has stopped at a time somebody liked, and the fourth runs backward so slowly that it is right more often than the others. Nobody winds them and none has run down.",
    ),
    (
        "kept-parlour",
        &["armchair", "armchairs", "chair", "chairs", "fire", "curtain", "curtains"],
        "One armchair has kept the shape of whoever sits up; the other is kept for company and has kept no shape at all. The fire is banked under its own ash, and the curtains are drawn so that it is the same hour in here whenever you come.",
    ),
    (
        "kept-kitchen",
        &["pot", "range", "soup"],
        "The pot is a third full. It was a third full yesterday. Something goes in when something comes out, and the range under it has not been cold in the time the table has been scrubbed pale.",
    ),
    (
        "kept-kitchen",
        &["salt box", "salt", "box", "lid", "table"],
        "The salt box's lid is worn to the shape of a thumb, and not all the thumbs were the same size. A pinch from it goes into everything, and into the pot twice.",
    ),
    (
        "kept-landing",
        &["sign", "correction", "top step"],
        "MIND THE STEP, in paint. Under it, in ink: \"which step?\" Under that, in pencil, smaller: \"the top one. It minds you back.\"",
    ),
    (
        "kept-landing",
        &["desk", "shelf", "letters", "letter", "window"],
        "Other people's letters, a shelf of them, each waiting to be copied fair and sent on in a better hand than it came in. The one on the sloping desk stops halfway down the page at a word the copyist has not been able to read for some days.",
    ),
    (
        "kept-bedroom",
        &["quilt", "bed", "quilts"],
        "A quilt made of other quilts: a corner of somebody's wedding, a square of a child's that was outgrown, a strip that was a curtain first. Where two of them meet the stitching changes hands.",
    ),
    (
        "kept-bedroom",
        &["basket", "work basket", "glove", "chair", "curtain", "button"],
        "The work basket is full to the handle and in order. On top is the glove with one finger done; under it, things waiting their turn that have been waiting since before the glove. The button on the curtain is sewn on with eight neat stitches and holds nothing.",
    ),
    (
        "kept-attic",
        &["chart", "rafters", "pencil"],
        "A printed chart of the sky, corrected in pencil until the print is the smaller part of it. Some stars are moved a finger's width, some struck out, and one is written in with a question mark and tonight's date, whatever tonight is.",
    ),
    (
        "kept-attic",
        &["skylight", "book", "east window", "window"],
        "The skylight is propped on a book of tables, open face down, its spine broken at the page for this month. Through the east window the light is a little ahead: it is already a few minutes later over there.",
    ),
    // R252, 12-11, the fourth: the Exergue District and the LetterForm Archive,
    // beside the reads each has in its own code (the steps, the slate, the dies,
    // the plate, the balance, the register, the Purse, the plaque; the sheets,
    // the card, the ledger, the stick). No word here is one of theirs.
    (
        "exergue-stair",
        &["press", "stone", "feet"],
        "Put a palm flat to the wall and the press is there, one slow stroke and a long wait, as if each coin were thought about first. The stone has carried it so long that the steps are worn deepest where the beat is strongest.",
    ),
    (
        "counting-bar",
        &["glass", "glasses", "tapster"],
        "The glass is thick at the foot and heavier than what is in it. The tapster fills it to a line a finger under the rim, every time, and has never been seen to top one up: what is short was weighed, and is owed to no one.",
    ),
    (
        "die-room",
        &["filings", "floor", "shears", "seams"],
        "Steel filings in the seams of the floor, bright as a spilled word. Each is the edge of some coin that came out a hair too wide, trimmed back to what it was meant to be worth. Nobody sweeps them: they are counted where they lie.",
    ),
    (
        "striking-floor",
        &["beam", "beams", "dust", "floor"],
        "The beams swing out and back, slow enough to count, and the count is never the same twice in an hour. The dust is metal, fine as flour and warm from the floor. It is on your sleeve already, and it will be on whatever you carry out.",
    ),
    (
        "assay-office",
        &["furnace", "bell", "glass bell", "loaf"],
        "A furnace the size of a loaf, with a door the size of a thumb. It is never let go out, and what goes in is a pinch at a time. The glass bell over the balance is there for the same reason: a breath weighs something in here.",
    ),
    (
        "mintmark-hall",
        &["stool", "cushion", "clerk"],
        "The clerk's stool, with the dent of a long sitting still in the cushion and still a little warm. The pen on the ledge beside it is wet. Whoever keeps the register has stepped out between one entry and the next, and has done so for as long as anyone has looked.",
    ),
    (
        "purse-room",
        &["door", "vault door", "vault"],
        "A round door a forearm thick, standing open on hinges that have set that way. There are bolt holes all round its rim and no bolts in them. It was made to shut on the Purse, and the two beside the plinth were found to be cheaper.",
    ),
    (
        "exergue",
        &["press", "ceiling", "above", "quiet"],
        "Overhead, where the press should be, nothing. It does not strike while anyone stands under it. Listen long enough and there is the tick of metal cooling, a coin at a time, and then not even that.",
    ),
    (
        "specimen-hall",
        &["drawer", "drawers", "fount", "founts", "label", "labels"],
        "Flat drawers to the ceiling, each with a fount's name on a card in the brass: Bourgeois, Brevier, Long Primer, Great Primer. Most are stuck with the damp of a century. The one that opens holds a single letter, an e, worn to a shine by having been needed most.",
    ),
    (
        "specimen-hall",
        &["shade", "shades", "table", "doors"],
        "Green shades down the long table, each over its own pool of light, so that whoever reads here reads alone in company. The four doors to the cabinets have no names on them: a compositor knows a fount by its look, and it was thought a visitor could learn.",
    ),
    (
        "hellbox",
        &["type", "sorts", "heap", "lamp", "steps"],
        "Worn type by the bathful: an a with its bowl filled in, an h with a broken back, a comma ground down to a full stop. Every one was set in something once. By the one lamp somebody picks through them each night for the few that will still print, and finds enough.",
    ),
    (
        "italic-cabinet",
        &["drawers", "founts", "italics", "letters", "desk"],
        "Every sort in the drawer leans the same way, a little farther than is safe, like people walking into wind. Set a line of them and the line seems to have already left. The desk is sloped to match, and nothing put down on it stays put down.",
    ),
    (
        "capitals-cabinet",
        &["letters", "wooden letters", "capitals", "wood"],
        "Wooden letters a hand high, stacked on edge like plates, each black on its face and pale on its back where the ink never reached. An A at the front has been used so often its point is rounded. They were cut to be read from across a street, and in here they shout.",
    ),
    (
        "blackletter-press",
        &["press", "hand press", "ink", "iron"],
        "An iron hand press with a bar worn bright where a hundred years of palms have pulled it. The ink on its frame has dried in layers like the rings of a tree. Pull the bar and it comes a little way, easily, and then stops against the weight of the last job.",
    ),
    (
        "blackletter-press",
        &["cases", "case", "floor"],
        "Cases of blackletter, each sort as heavy as a key. The floor has sunk a finger's depth under them and the cases stand level all the same, on wedges somebody keeps adding to.",
    ),
    (
        "old-style-case",
        &["long s", "letter", "cabinet"],
        "The long s, which stands inside a word like an f that has lost its bar, and gives way to the round one only at the word's end. A printer of those years set it without thinking. A later hand has to think every time, and it is in the thinking that a hand shows.",
    ),
    (
        "case-room",
        &["typewriter", "typewriters", "row", "keys"],
        "A row of typewriters, each with a letter worn off its commonest key. Every stroke moves the carriage the same distance, for an i as for an m, so the machine never has to know what it is writing. The faces in the drawers were cut to look like that on purpose.",
    ),
    (
        "small-capitals",
        &["founts", "capitals", "small capitals", "cabinet", "drawers"],
        "Two sizes in one drawer: capitals at their full height, and the small ones cut to stand no taller than an x. Set among lowercase, the small ones do not interrupt. They are how a careful printer says a thing twice without being caught at it.",
    ),
    (
        "turned-sorts",
        &["wall", "proofs", "proof", "pins"],
        "Proofs pinned three deep, brown at the edges, each with one letter standing on its head and a ring of pencil round it. Some have a second ring in a different pencil, and a date, years after: an apprentice come back as a journeyman to look at his own.",
    ),
    (
        "spacing-bench",
        &["bench", "brass", "spaces", "paper"],
        "Slips of brass thin enough to bend with a breath, and paper thinner than that, sorted by thickness into a tray of a dozen wells. None of them prints. A word is made wider by what is put between its letters, and a reader feels it before he sees it.",
    ),
    (
        "dead-letters",
        &["pigeonholes", "pigeonhole", "holes"],
        "Pigeonholes with a name under each, and under some of the names a second name, where the first was forgotten and somebody else took it up. The letters lie as they were left. None is sealed: there was never anyone to keep them from.",
    ),
    (
        "dead-letters",
        &["table", "lamp", "stool", "sorting table"],
        "The sorting table is bare and the lamp over it is lit. The stool has never been sat on, by the look of its rungs. What comes here is sorted the moment it comes, and then waits, which is the long part of the work.",
    ),
    // R252, 12-11, the fifth and last (David: "lets finish r252"): the Conclave's
    // other things, the branch line's halts and its carriage, the trail's four,
    // the Vellum Way, the watch fire, the two tutorial offices, the shop and the
    // Lees. No word here is one the rooms' own reads take.
    (
        "escapement-stair",
        &["wheel", "wheels", "teeth", "tooth", "step", "steps"],
        "Two toothed wheels, each taller than the stair is wide, turning against one another a tooth at a time. A step is held until its tooth passes and then given to you. Hurry and the stair is simply not there yet.",
    ),
    (
        "escapement-stair",
        &["bell", "ticking", "tick"],
        "Under the ticking, a second sound that is not quite a sound: a bell struck for order long enough ago that only the last of its ring is left, and that has been the last of it for years.",
    ),
    (
        "brass-rail",
        &["rail", "brass rail", "brass"],
        "Brass, at the height of a waist, polished by hands and by nothing else. It is warm along its whole length. Nothing is written on it and nothing needs to be: everyone who has come this far has known what it is for.",
    ),
    (
        "brass-rail",
        &["carpet", "floor", "line"],
        "On this side the boards are worn in a line a foot from the rail, where people have stood and waited to be asked across. Past it the carpet is a red a little deeper, and has no wear on it at all.",
    ),
    (
        "petition-gallery",
        &["door", "doors", "double door", "wood"],
        "A double door, shut, with no handle on this side. The wood at shoulder height is darker where people have leaned to listen. What comes through is a murmur with the shape of a sentence and none of its words.",
    ),
    (
        "robing-room",
        &["cord", "cords", "red cord"],
        "A red cord at each shoulder, knotted once. The knots are all the same knot and were not all tied by the same hand: some are tight and small, some loose, and one has been retied so often the cord has gone pale there.",
    ),
    (
        "tally-room",
        &["tube", "brass tube", "scale", "desk"],
        "The tube is brass and as wide as a wrist, and cold from the height it has come down. The scale under it has pans no bigger than a thumbnail. An hour's figures weigh what a moth weighs, and are weighed all the same, before a word of them is read.",
    ),
    (
        "book-lectern",
        &["ink"],
        "Touch the margin and your finger comes away clean. The ink is wet only where a number stands, and stays wet for as long as you look at it.",
    ),
    (
        "roll-hall",
        &["chalk", "tray"],
        "A whole stick of chalk in the tray, squared at both ends. Yesterday's is nowhere. Whether it was used up or only replaced, the tray does not say, and the dust under it is swept.",
    ),
    (
        "minute-room",
        &["shelves", "shelf", "spines", "spine", "gold"],
        "Spines a finger wide, each dated in gold, and the gold brighter toward the door. The dates run in order with no day left out. At the far end of the lowest shelf there is room for a great many more, and no dust where they will stand.",
    ),
    (
        "halt-postern",
        &["bench", "paint"],
        "The bench has been green, and brown, and a railway red, and green again; where the paint has chipped you can count them like the rings of a tree. Under all of it there may still be a bench.",
    ),
    (
        "halt-postern",
        &["pigeons", "pigeon", "rails", "lamp"],
        "The pigeons walk the platform's edge to the end, turn, and walk back, and look down the line at each turn. They have the air of having been told a time.",
    ),
    (
        "halt-namery",
        &["labels", "label", "bench", "lamp"],
        "BENCH, in a clerk's capitals, on a card tied to the bench. LAMP, on the lamp. Smaller cards hang from the larger: LABEL. Somebody was sent to do this once and has not been told to stop.",
    ),
    (
        "halt-namery",
        &["pigeons", "pigeon"],
        "A card lies face up on the boards with a hole where its string was. PIGEONS, it says. Three of them are standing on it and will not be moved, which makes it truer than most of the others.",
    ),
    (
        "halt-orchard",
        &["clock", "station clock"],
        "The station clock stands at a few minutes to, and is dusted. Its key hangs on a nail beside it. With the big one in sight above the trees, nobody has thought it polite to wind.",
    ),
    (
        "halt-orchard",
        &["waiting room", "roof", "branch", "boards", "bench"],
        "A bench, and over it a branch that has been let grow where a roof would go. It keeps off about half the rain. Now and then an hour drops from it, green, and knocks once on the boards.",
    ),
    (
        "halt-lookout",
        &["rail", "wind"],
        "An iron rail set into the hill, worn bright in one place by hands. The wind comes round the hill without warning and seems, each time, to have just thought of you.",
    ),
    (
        "halt-lookout",
        &["line", "rails", "circle"],
        "From here the line runs out of the dark behind the Library, round by the orchard and the heap, and back under your feet. END OF THE LINE, says the board, and the rails go on past it without slowing.",
    ),
    (
        "halt-midden",
        &["wagon", "siding"],
        "A wagon on the siding with its tarpaulin roped down and grass grown up through its wheels. The chalk on its side has weathered to a ghost of a word. The pigeons, who know what is in it, are not saying.",
    ),
    (
        "halt-midden",
        &["bench", "brick", "sleepers", "pigeons", "pigeon"],
        "Three legs and a brick, and it sits level, which is more than the platform does. The pigeons here are a size larger than the ones up the line and have stopped walking anywhere.",
    ),
    (
        "branch-carriage",
        &["umbrella", "rack", "luggage rack"],
        "A black umbrella, furled, in the rack. It is dry. It has gone round the line more times than any passenger, and each guard has left it for the one who must surely be coming back.",
    ),
    (
        "branch-carriage",
        &["sign", "window", "windows", "seats", "seat"],
        "DO NOT LEAN OUT OF THE WINDOW. Under it, in the same paint and a smaller brush: IT KNOWS. The window is open a hand's width and will not go farther either way.",
    ),
    (
        "trail-paddock",
        &["trough", "leaf", "rain"],
        "A stone trough, full to a finger under its lip with rain. One leaf floats in it, and it is always the one leaf, and it is never in the same place twice.",
    ),
    (
        "trail-paddock",
        &["gate", "grass"],
        "The grass is as short as if cut this morning and has no blade bent. The gate hangs true and swings shut on its own weight, slowly, as a door is held for somebody a step behind.",
    ),
    (
        "trail-well",
        &["bucket", "chain", "roof", "coin"],
        "The bucket comes up empty and cold, with a ring of wet where a coin might have lain. Let it down again and the chain runs out longer than the well can be deep, and then goes slack, gently, as if taken.",
    ),
    (
        "trail-afternoon",
        &["bees", "bee", "flowers", "flower", "sun", "wall", "shadows", "shadow"],
        "A bee works along the row and is at the third flower. Look away and back and it is at the third flower. The shadow of the wall lies where it lay, with a sharp edge, on grass where the dew has neither dried nor come down.",
    ),
    (
        "trail-lookout",
        &["hill", "fog", "house"],
        "A bald hill, with the grass worn off its top by standing. The fog and the house lie behind and below it, round the shoulder, where the plate does not point and the bench does not face.",
    ),
    (
        "vellum-1",
        &["accounts", "figures", "hide", "wall", "walls"],
        "Columns, ruled, and at the foot of each a hollow in the hide where a total was pressed hard and scraped harder. The figures above can be guessed. What they came to was the part somebody wanted gone.",
    ),
    (
        "vellum-2",
        &["hand", "hide", "vein", "wall", "walls"],
        "Two hands, one under the other. The older leans left and the newer right, and where they cross they make letters neither of them wrote.",
    ),
    (
        "vellum-3",
        &["prayer", "recipe", "wall", "walls"],
        "Of the prayer, one capital, red, too deep to scrape. Of the recipe, a stain. The third thing that was to be written here was never begun, and the skin has been waiting for it with the patience of something already dead.",
    ),
    (
        "vellum-4",
        &["hole", "writing", "wall", "walls"],
        "A hole the size of a thumb, its edge thickened like a healed cut. The first hand breaks a word either side of it. The second, a hundred years on, writes a smaller word that fits.",
    ),
    (
        "vellum-5",
        &["music", "debts", "face", "hide"],
        "Staves of five lines, and on them names and sums where the notes should be. Under the sums a face, a brow and one eye and the start of a mouth, drawn by somebody who was called away or who saw that it was going to be a likeness.",
    ),
    (
        "vellum-6",
        &["writing", "skin", "wall", "walls"],
        "Lines so close they touch, in a hand shrunk to save the skin. The scraper took them all the same and left the ruling, which was scored and cannot be taken.",
    ),
    (
        "vellum-7",
        &["light", "skin", "name", "date"],
        "A name and a date, in the plainest hand of the five, and after them a space the width of a line. Everything this skin was made to hold later was written over that space. It is still the clearest thing here.",
    ),
    (
        "vellum-8",
        &["hide", "light", "wall", "walls"],
        "No ink, and no ghost of ink. The scraper went over this one a last time with nothing to take off, as a hand smooths a sheet on a bed nobody is going to sleep in.",
    ),
    (
        "vellum-9",
        &["shadow", "pen", "wall", "walls"],
        "Tilt your head and the furrows show, line under line, where a pen pressed on a word it meant. Your shadow lies over them on the far side like somebody reading across from you.",
    ),
    (
        "vellum-end",
        &["leaf", "skin", "blank"],
        "Blank, and never ruled. A binder leaves one at the back so the last word of a book has something between it and the board. Nothing was meant to go here, and it is the only skin on the Way that has not been scraped.",
    ),
    (
        "watch-fire",
        &["fire", "stones", "ring"],
        "The fire is the size it was. Nobody feeds it while you watch; turn to the water and back and there is a new log on, already caught. The stones of the ring are black on the inside and warm on the out.",
    ),
    (
        "watch-fire",
        &["blankets", "blanket", "kettle", "log"],
        "Blankets folded in a stack, the top one still holding a little warmth. The kettle is full and not quite on the boil. Whoever sat here last left it as they found it, and so did whoever was before them.",
    ),
    (
        "errata-desk",
        &["desk", "heap", "errata", "corrections"],
        "For \"the door\" read \"a door\". For \"was\" read \"had been\". For \"you\" read. The top one stops there, and is the one that is moving.",
    ),
    (
        "blue-pencil",
        &["files", "file", "desk", "blinds", "pencil"],
        "A file lies open. Every third line is struck through in blue, straight, with a rule. What is left still reads as sentences, and they say something else.",
    ),
    (
        "souvenir-shop",
        &["counter", "lantern", "dust"],
        "The counter is worn in two places, a hand's width apart, where things are set down to be looked at and where they are slid back. The side they are slid back on is worn deeper.",
    ),
    (
        "lees",
        &["cask", "tap"],
        "A cask on its side, taller lying down than you are standing. The tap is open and nothing runs from it: what is left is below the tap, a finger deep, and has to be reached for.",
    ),
    (
        "lees",
        &["marks", "chalk", "stave", "chalk marks", "mark"],
        "Twelve chalk marks on the stave in a row, eleven struck through with the same stroke. The twelfth is fainter than the others, as if drawn first.",
    ),
];

/// What `read <a thing this room's text names>` gives, if the room names it.
pub fn read(world: &World, actor: &str, room: EntityId, arg: &str) -> Option<Outcome> {
    let key = plain_str(world, room, ROOM, "key")?;
    let a = arg.trim().to_lowercase();
    let a = a
        .trim_start_matches("the ")
        .trim_start_matches("a ")
        .trim_start_matches("an ");
    // C11: the Visitors' Book on the Kept House's hall table.
    if let Some(page) = super::kept::read_book(world, room, actor, a) {
        return Some(page);
    }
    // The Souvenir Shop's card (the Night's Watch: in the room's text, and "not here").
    if key == super::shop::KEY && (a == "card" || a == "sign" || a == "blind") {
        let text = match super::shop::closed(world) {
            Some(shut) => shut,
            None => "No card hangs in the door today: the blind is up and the shop is open. On a holiday of the Conclave's it reads \"Shut. Things keep.\" (`almanac` names them.)".to_string(),
        };
        return Some(Outcome::new(text, json!({"read": "card"})));
    }
    if a.is_empty() {
        return None;
    }
    let (_, _, line) = NOUNS.iter().find(|(k, names, _)| {
        *k == key
            && names
                .iter()
                .any(|n| a == *n || a.split_whitespace().any(|w| w == *n))
    })?;
    // L4: where a trail ends here, the first reading says there is a second.
    let further = super::lore::further(world, room, a)
        .map(|w| format!(" (There is more to be made of this: `study {w}`.)"))
        .unwrap_or_default();
    Some(Outcome::new(
        format!("{}{further}", line.replace("{you}", actor)),
        json!({"room": key, "read": a}),
    ))
}

/// A thing no list names, that the room's own text does: the sentences that hold the
/// word, as the room wrote them. For a builder's room, whose slate is only words.
pub fn in_text(world: &World, room: EntityId, arg: &str) -> Option<Outcome> {
    let text = plain_str(world, room, ROOM, "description")?;
    let a = arg.trim().trim_matches('"').to_lowercase();
    let a = a
        .trim_start_matches("the ")
        .trim_start_matches("a ")
        .trim_start_matches("an ");
    // "here" and its like are the room itself, and are answered as the room.
    if ["here", "room", "this room", "this", "all", "everything"].contains(&a) {
        return None;
    }
    if a.chars().count() < 3 || a.split_whitespace().count() > 3 {
        return None;
    }
    let has = |s: &str| {
        let low = s.to_lowercase();
        low.match_indices(a).any(|(i, _)| {
            let before = low[..i].chars().next_back();
            let after = low[i + a.len()..].chars().next();
            !before.is_some_and(char::is_alphanumeric)
                && !after.is_some_and(|c| c.is_alphanumeric() && c != 's')
        })
    };
    // Sentences, kept with their stops; a quoted line stays with what leads into it.
    let mut parts: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in text.chars() {
        cur.push(c);
        if c == '"' || c == '\u{201c}' || c == '\u{201d}' {
            quoted = !quoted;
        }
        if !quoted && matches!(c, '.' | '!' | '?') {
            parts.push(std::mem::take(&mut cur).trim().to_string());
        }
    }
    if !cur.trim().is_empty() {
        parts.push(cur.trim().to_string());
    }
    let hits: Vec<&String> = parts.iter().filter(|p| has(p)).take(3).collect();
    if hits.is_empty() {
        return None;
    }
    let name = plain_str(world, room, ROOM, "name").unwrap_or("this room");
    let said = hits
        .iter()
        .map(|h| h.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    Some(Outcome::new(
        // (Watches 72 and 73: "`read bucket/chain/roof` gives the room line again":
        // it does, and the line now says first that there is nothing more.)
        format!("Nothing more is written of the {a} than {name}'s own words for it, and reading it closer finds no more: {said}"),
        json!({"read": a, "from_text": true, "sentences": hits}),
    ))
}

/// The first word each of a room's read things answers to, for bare `read`'s list.
pub fn names_for(world: &World, room: EntityId) -> Vec<&'static str> {
    let key = plain_str(world, room, ROOM, "key").unwrap_or("");
    NOUNS
        .iter()
        .filter(|(k, names, _)| *k == key && !names.is_empty())
        .map(|(_, names, _)| names[0])
        .collect()
}

#[cfg(test)]
pub fn rooms() -> Vec<&'static str> {
    NOUNS.iter().map(|(k, _, _)| *k).collect()
}
