"""voices2.py: the second sitting of the VOICES lane. Dot's lines that had been waiting ("later": true), and the weak old ones that
lost a blind hearing against a new reading. Rooms and tools are voices.py's; run with venv/bin/python, after voices.py if both are run,
because the lines in AGAIN take the place of what that one delivers. TAKES has every reading that was judged, PICK the one that is used."""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from voices import *
A1, A2, A3, A4, A5, A6 = "2GOBnvO2leB3TyWyuQxL", "DMHmkIJlU7dJCOUSqFka", "elssxC0eJgrkj1hBvAxb", "5ykBvieAO9d4I8nwHe2Z", "rweAFrw13GYohYne2t5p", "N66W3BKdQZQIE5jvxJX3"
H1, H2, F1, F2, P1, P2 = "83aDNfOG7pUaGzdcVj2n", "E4L3lpHBn1JLrArykA8V", "h4Cmj9gfCwptRMUuDGlw", "WM7P79LwTD9JhzUNgRKO", "Ow8dLPatlHlfiuMdBdob", "NtZ8UJrObif3kSaqDl8z"
Q1, Q2, D1, D2, R1, R2 = "6jQajWbJCMIlDDAhPrW4", "l8ifngs4TmVwbtffYqwX", "31ruuGpR9psKXNrXOvkP", "ORJMYKOlkbZC96lbO9Xv", "YY1wnVaUIGi7g23HyyBM", "r2OmmEILcJPm9P70ttUP"
B1, B2, S1, S2, S3, S4 = "ki576cmRypuQrgWYtdSH", "NfqQqYzd6I8nGpLPBuwY", "1SQOhGRDjLVtNhS8RcuR", "h7dIioLkk80u7DdH38yH", "iUzyYQJCErL046bxSojD", "uzT13FM4H5tJrL12aiKo"
V1, V2 = "RrDr7YtjzAb1m9v6WbMc", "nSvd07x61HXoVHSpqxqs"
Y1, Y2, Z1, Z2 = "9jgzfNJGDwisSIY3gFaB", "iOan724GvAQ4hRRqLPVY", "NQwAXxbdrPjlUyWXlQdn", "UDEHw5DezCnQTH6C6w1W"
W1, W2, X1, X2, X3, X4 = "F4QiIusPAqbnB6XClJ1e", "1unR5QcHlhgVrbkG4nfe", "7gCxO12feP96VZZ7n0s2", "OaVfvWEUo39gKYp1AwBq", "2IJP0IJ5sQcySHEZFxcp", "703jAMULVm7Pf6rmuow6"
TAKES = {  # line: (recording, from, to), ...
    "first_door": [(F1, 0.01, 10.03), (F2, 0.01, 10.03)],
    "gnome_1": [(F1, 10.96, 14.99), (F2, 10.65, 14.67)],
    "gnome_2": [(F1, 15.53, 19.55), (F2, 15.21, 19.39)],
    "node_1": [(F1, 20.09, 24.83), (F2, 19.85, 24.43)],
    "vacuum_1": [(F1, 25.29, 28.99), (F2, 24.81, 28.61)],
    "library_1": [(F1, 29.45, 34.03), (F2, 29.18, 33.47)],
    "pinata_1": [(P1, 0.09, 4.83), (P2, 0.09, 4.75)],
    "nest_1": [(P1, 6.33, 11.79), (P2, 5.82, 11.31)],
    "by_hand_1": [(P1, 12.58, 19.95), (P2, 11.61, 19.18)],
    "tube_1": [(P1, 20.81, 27.07), (P2, 19.74, 25.87)],
    "drill_1": [(P1, 27.82, 33.07), (P2, 26.33, 31.39)],
    "drill_through": [(P1, 33.66, 38.11), (P2, 31.61, 35.87)],
    "phone_1": [(Q1, 0, 5.31), (Q2, 0.01, 5.18)],
    "phone_up": [(Q1, 5.61, 10.03), (Q2, 5.89, 10.14), (V1, 0.09, 4.75), (V2, 0.09, 4.67)],
    "doll_1": [(Q1, 10.46, 15.39), (Q2, 10.78, 15.79)],
    "hollow_1": [(H1, 0.01, 6.03), (H2, 0.01, 5.99)],
    "hollow_front": [(H1, 7.26, 12.99), (H2, 7.34, 12.87)],
    "hollow_nobody": [(H1, 13.66, 18.11), (H2, 13.84, 18.19), (V1, 11.93, 15.95), (V2, 11.37, 15.07)],
    "hollow_fall": [(H1, 18.57, 23.39), (H2, 19.21, 24.19), (V1, 16.7, 21.07), (V2, 15.53, 20.11)],
    "hollow_wait": [(A1, 9.45, 12.59), (A2, 9.76, 12.91), (H1, 23.93, 27.47), (H2, 25.28, 28.99), (V1, 21.75, 25.23), (V2, 20.33, 23.71)],
    "hollow_answer": [(A1, 0.09, 4.31), (A1, 5.05, 8.87), (A2, 0.09, 4.35), (A2, 5.29, 9.15), (H1, 27.99, 31.95), (H2, 30.13, 34.15), (A3, 3.82, 8.43), (A3, 9.1, 13.39), (A3, 13.85, 18.43), (A4, 3.77, 8.38), (A4, 9.13, 13.71), (A4, 14.45, 19.23), (A5, 4.93, 8.79), (A5, 9.37, 13.43), (A5, 14.12, 18.35), (A6, 4.97, 9.15), (A6, 9.77, 13.83), (A6, 14.49, 18.91)],
    "hollow_gone": [(H1, 32.46, 39.31), (H2, 35.21, 41.95)],
    "eclipse_1": [(Q1, 15.85, 23.95), (Q2, 16.25, 24.35)],
    "stars_1": [(Q1, 24.25, 26.83), (Q2, 24.65, 27.36), (V1, 8.73, 11.35), (V2, 8.17, 10.83)],
    "storm_1": [(Q1, 27.1, 33.23), (Q2, 27.53, 33.63)],
    "devils_1": [(D1, 0, 3.55), (D2, 0, 3.55), (Z1, 0.01, 3.72), (Z2, 0, 3.66)],
    "bloom_1": [(D1, 4.56, 10.99), (D2, 4.46, 10.51)],
    "whiteout_1": [(D1, 11.93, 16.14), (D2, 11.21, 15.53), (Y1, 6.95, 11.91), (Y2, 6.71, 11.59)],
    "rang_1": [(R1, 0.09, 4.03), (R2, 0.01, 3.83), (V1, 46.17, 49.55), (V2, 44.01, 47.47)],
    "rang_early_1": [(R1, 4.78, 7.23), (R2, 4.57, 6.95)],
    "lunch_1": [(R1, 8.08, 11.71), (R2, 7.77, 11.39)],
    "land_pebble_1": [(R1, 12.49, 16.51), (R2, 12.09, 16.55)],
    "start_pebble_1": [(R1, 17.37, 20.75), (R2, 17.29, 20.71), (Y1, 22.41, 25.68), (Y2, 21.85, 24.87)],
    "start_pebble_2": [(R1, 21.6, 24.83), (R2, 21.44, 24.35)],
    "land_brrrr_1": [(B1, 0, 7.71), (B2, 0, 7.63), (V1, 38.86, 45.55), (V2, 36.86, 43.47)],
    "start_brrrr_1": [(B1, 8.78, 12.85), (B2, 8.54, 12.67)],
    "start_brrrr_2": [(B1, 13.74, 18.43), (B2, 13.5, 18.43)],
    "shot_moon": [(B1, 19.38, 25.87), (B2, 19.46, 26.13)],
    "shot_mars": [(B1, 26.14, 29.48), (B2, 26.57, 30.29), (Y1, 12.96, 16.75), (Y2, 12.73, 16.27)],
    "shot_pebble": [(B1, 29.84, 33.15), (B2, 30.78, 34.11)],
    "shot_brrrr": [(S1, 0.01, 2.19), (S2, 0.09, 2.15), (S3, 7.05, 9.27), (S4, 7.61, 10.11)],
    "shot_dark": [(S1, 2.92, 5.07), (S2, 2.81, 5.07), (S3, 9.72, 11.59), (S4, 10.89, 12.91)],
    "camp_telly": [(S1, 5.61, 10.79), (S2, 5.9, 11.31), (S3, 12.15, 17.11), (S4, 13.69, 18.87)],
    "camp_mast": [(S1, 11.13, 15.51), (S2, 11.77, 16.23), (S3, 17.45, 21.67), (S4, 19.53, 23.83), (V1, 25.85, 29.31), (V2, 24.17, 27.55)],
    "recess_1": [(S1, 16.09, 22.43), (S2, 17.13, 23.51), (S3, 22.33, 28.55), (S4, 24.81, 31.19)],
    "hiccups_1": [(S1, 22.65, 26.11), (S2, 24.09, 27.87), (S3, 28.97, 32.47), (S4, 31.93, 35.43), (Y1, 17.69, 21.43), (Y2, 17.21, 20.87)],
    "windup_1": [(W1, 0.01, 4.59), (W2, 0, 4.75)],
    "jack_1": [(W1, 5.21, 10.95), (W2, 5.53, 11.09)],
    "dog_1": [(W1, 11.82, 17.11), (W2, 11.93, 17.43), (S3, 0.01, 6.27), (S4, 0.09, 6.27)],
    "dog_loose_1": [(W1, 17.93, 20.23), (W2, 18.25, 20.47), (V1, 5.82, 8.03), (V2, 5.37, 7.71)],
    "hand_shadow_1": [(D1, 17.05, 21.43), (D2, 16.33, 20.72), (V1, 30.41, 34.27), (V2, 28.57, 32.51)],
    "hand_comes_1": [(D1, 22.17, 26.38), (D2, 21.29, 25.33)],
    "hand_waves_1": [(D1, 26.97, 31.07), (D2, 25.74, 29.47), (V1, 34.73, 38.22), (V2, 33.02, 36.35)],
    "death_1": [(X1, 0.07, 4.19), (X1, 15.53, 19.73), (X2, 0.11, 4.51), (X2, 15.27, 19.35)],
    "death_2": [(X1, 5.11, 10.87), (X1, 20.49, 25.83), (X2, 5.26, 10.43), (X2, 19.93, 25.03), (S3, 32.89, 37.87), (S4, 36.33, 41.23), (Z1, 3.93, 8.15), (Z1, 11.83, 16.07), (Z2, 3.93, 8.59), (Z2, 12.57, 17.07)],
    "death_3": [(X1, 11.64, 14.87), (X1, 26.57, 30.27), (X2, 11.02, 14.59), (X2, 25.61, 29.23), (X3, 2.25, 7.71), (X3, 8.09, 12.71), (X3, 13.45, 18.03), (X4, 2.41, 7.67), (X4, 8.01, 12.68), (X4, 12.97, 17.55), (Z1, 8.59, 11.51), (Z1, 16.33, 20.27), (Z2, 8.89, 12.19), (Z2, 17.63, 21.31)],
    "boss_judge_1": [(W1, 20.97, 26.47), (W2, 21.26, 26.63), (Y1, 0.01, 5.67), (Y1, 26.41, 31.55), (Y2, 0.01, 5.55), (Y2, 25.77, 31.07)],
    "mini_1": [(W1, 27.24, 30.23), (W2, 27.4, 30.47)],
    "start_dark_2": [(W1, 30.81, 34.27), (W2, 31.05, 34.51)],
}
PICK = dict(first_door=0, gnome_1=0, gnome_2=0, node_1=0, vacuum_1=0, library_1=1, pinata_1=1, nest_1=1, by_hand_1=1, tube_1=1, drill_1=1, drill_through=0, phone_1=1, phone_up=2, doll_1=1,
    hollow_1=0, hollow_front=1, hollow_nobody=3, hollow_fall=3, hollow_wait=4, hollow_answer=14, hollow_gone=0, eclipse_1=1, stars_1=1, storm_1=0, devils_1=0, bloom_1=0, whiteout_1=3,
    rang_1=0, rang_early_1=1, lunch_1=0, land_pebble_1=1, start_pebble_1=2, start_pebble_2=1, land_brrrr_1=3, start_brrrr_1=1, start_brrrr_2=1, shot_moon=0, shot_mars=3, shot_pebble=0, shot_brrrr=2, shot_dark=2,
    camp_telly=2, camp_mast=4, recess_1=2, hiccups_1=4, windup_1=1, jack_1=0, dog_1=1, dog_loose_1=2, hand_shadow_1=0, hand_comes_1=1, hand_waves_1=3,
    death_1=3, death_2=6, boss_judge_1=0, mini_1=0, start_dark_2=0)
KEEP = ["death_3"]                                                 # asked for again in three sittings; the old reading was preferred in most of the shuffled hearings, so voices.py's stays
AGAIN = ["death_1", "death_2", "boss_judge_1", "mini_1", "start_dark_2"]   # the new reading was preferred: it takes the old one's name, and the old one's row leaves lanes/voices.json
LONG = dict(whiteout_1=1.2, hollow_answer=1.0, hollow_nobody=1.0, hollow_1=1.0, shot_moon=1.1, phone_up=1.0, hand_shadow_1=1.0, recess_1=.95)   # silences that are part of the line may last this long
def spoken(lid, take=None):
    """(finished, clean, recording) of a line"""
    g, a, b = TAKES[lid][PICK.get(lid, 0) if take is None else take]; x = pauses(clean(g, a, b), LONG.get(lid, .75))
    return (kitchen if lid == "shot_dark" else dot)(x), finish(x), g
def scripts():
    """every line anybody has written, whichever branch it was written on: SCRIPTS may name more files, separated by colons"""
    here = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))); S = {}
    paths = [p for p in os.environ.get("SCRIPTS", "").split(":") if p] or [p for p in (here + "/assets/sound/script.json", ROOT + "/script2.json") if os.path.exists(p)]
    for p in paths:
        for l in json.load(open(p)): S.setdefault(l["id"], l)
    p = os.path.join(ROOT, "lanes", "voices2.json")                # what this checkout's script does not have (another branch wrote it) stands in the ledger
    for r in json.load(open(p)) if os.path.exists(p) else (): S.setdefault(r["name"][2:], dict(id=r["name"][2:], text=r["text"], how=r["why"], who=r["who"]))
    return S
if __name__ == "__main__":
    L = Lane("voices2"); S = scripts(); CLEAN = os.path.join(OUT, "clean"); os.makedirs(CLEAN, exist_ok=True)
    for lid in TAKES:
        if lid in KEEP: continue                                   # judged, and the old reading stays
        l = S[lid]; y, c, g = spoken(lid); save(c, os.path.join(CLEAN, lid + ".wav")); L.put("v_" + lid, 0, y, ids=[g], why=l["how"], text=l["text"], who=l["who"])
    L.done()
    p = os.path.join(ROOT, "lanes", "voices.json"); rows = json.load(open(p)); left = [r for r in rows if r["name"] not in ["v_" + i for i in AGAIN]]   # a name may stand in one ledger only: bank.py stops at two
    if len(left) < len(rows): json.dump(left, open(p + ".tmp", "w"), indent=1); os.replace(p + ".tmp", p); print(len(rows) - len(left), "older readings left lanes/voices.json")
