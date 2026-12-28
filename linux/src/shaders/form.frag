// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// A line round a rectangle, or the rectangle filled.

precision highp float;

uniform vec2 size;
uniform float alpha;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

uniform vec2 middle;
uniform vec2 reach;
uniform float radius;
uniform float wide;
uniform float soft;
// The cosine and the sine of the angle that it leans by.
uniform vec2 lean;
uniform vec4 colour;

varying vec2 v_coords;

// How far `at` is from the edge of a rectangle with round corners; less than
// nothing inside it. `at` counts from its middle, `reach` is half its size.
float edge(vec2 at, vec2 reach, float radius) {
    float r = min(radius, min(reach.x, reach.y));
    vec2 past = abs(at) - reach + r;
    return min(max(past.x, past.y), 0.0) + length(max(past, 0.0)) - r;
}

void main() {
    vec2 at = v_coords * size - middle;
    at = vec2(dot(at, lean), dot(at, vec2(-lean.y, lean.x)));
    float away = edge(at, reach, radius);
    float within = 1.0 - smoothstep(-soft, soft, away);
    float hole = 1.0 - smoothstep(-soft, soft, away + wide);
    gl_FragColor = colour * (within - hole) * alpha;
}
