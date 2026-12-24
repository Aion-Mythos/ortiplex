// SPDX-License-Identifier: MIT
// Continuous ("squircle") corner paths, Figma-style: each corner eases out of
// its straight edges instead of starting with a sudden bend.
.pragma library

function _corner(R, smoothing, budget) {
    let s = smoothing
    let p = (1 + s) * R
    if (p > budget) {           // not enough room: lower the smoothing first
        s = Math.max(0, Math.min(s, budget / R - 1))
        p = Math.min(p, budget)
    }
    const arcMeasure = 90 * (1 - s)
    const arc = Math.sin((arcMeasure / 2) * Math.PI / 180) * R * Math.SQRT2
    const alpha = (90 - arcMeasure) / 2
    const p3p4 = R * Math.tan((alpha / 2) * Math.PI / 180)
    const beta = 45 * s * Math.PI / 180
    const c = p3p4 * Math.cos(beta)
    const d = c * Math.tan(beta)
    const b = (p - arc - c - d) / 3
    const a = 2 * b
    return { R: R, p: p, a: a, b: b, c: c, d: d, arc: arc }
}

function _n(v) { return (Math.round(v * 1000) / 1000).toString() }

/// SVG path data for a w x h box at (x, y) with continuous corners of radius r.
function path(x, y, w, h, r, smoothing) {
    if (w <= 0 || h <= 0)
        return ""
    const budget = Math.min(w, h) / 2
    r = Math.max(0, Math.min(r, budget))
    if (r < 0.5)
        return "M" + _n(x) + " " + _n(y) + " h" + _n(w) + " v" + _n(h) + " h" + _n(-w) + " Z"
    const k = _corner(r, smoothing, budget)
    const R = _n(k.R), A = k.a, B = k.b, C = k.c, D = k.d, S = k.arc, P = k.p
    const n = _n
    return [
        "M", n(x + w - P), n(y),
        "c", n(A), "0", n(A + B), "0", n(A + B + C), n(D),
        "a", R, R, "0 0 1", n(S), n(S),
        "c", n(D), n(C), n(D), n(B + C), n(D), n(A + B + C),
        "L", n(x + w), n(y + h - P),
        "c", "0", n(A), "0", n(A + B), n(-D), n(A + B + C),
        "a", R, R, "0 0 1", n(-S), n(S),
        "c", n(-C), n(D), n(-(B + C)), n(D), n(-(A + B + C)), n(D),
        "L", n(x + P), n(y + h),
        "c", n(-A), "0", n(-(A + B)), "0", n(-(A + B + C)), n(-D),
        "a", R, R, "0 0 1", n(-S), n(-S),
        "c", n(-D), n(-C), n(-D), n(-(B + C)), n(-D), n(-(A + B + C)),
        "L", n(x), n(y + P),
        "c", "0", n(-A), "0", n(-(A + B)), n(D), n(-(A + B + C)),
        "a", R, R, "0 0 1", n(S), n(-S),
        "c", n(C), n(-D), n(B + C), n(-D), n(A + B + C), n(-D),
        "Z"
    ].join(" ")
}
