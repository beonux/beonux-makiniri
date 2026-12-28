// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// What a program drew, without the corners of its window.

//_DEFINES_

#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif

precision highp float;

#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif
uniform float alpha;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

uniform vec2 from;
uniform vec2 by;
uniform vec2 reach;
uniform float radius;

varying vec2 v_coords;

// How far `at` is from the edge of a rectangle with round corners; less than
// nothing inside it. `at` counts from its middle, `reach` is half its size.
float edge(vec2 at, vec2 reach, float radius) {
    float r = min(radius, min(reach.x, reach.y));
    vec2 past = abs(at) - reach + r;
    return min(max(past.x, past.y), 0.0) + length(max(past, 0.0)) - r;
}

void main() {
    vec4 colour = texture2D(tex, v_coords);
#if defined(NO_ALPHA)
    colour.a = 1.0;
#endif
    float away = edge(v_coords * by + from - reach, reach, radius);
    gl_FragColor = colour * (1.0 - smoothstep(-0.5, 0.5, away)) * alpha;
}
