// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// One of the two passes of a Gaussian blur: along a row, or down a column.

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

// From one point of the picture to the next in the direction of this pass,
// and half a point both ways: past it the picture would begin again.
uniform vec2 next;
uniform vec2 rim;

varying vec2 v_coords;

// Precomputed bilinear Gaussian taps for SOFT = 5.0 (n = -12..=12):
// 13 hardware-filtered samples, zero exp() calls and zero divisions per pixel.
void main() {
    vec2 lo = rim;
    vec2 hi = 1.0 - rim;
    vec3 sum = texture2D(tex, clamp(v_coords, lo, hi)).rgb * 0.0807799;
    sum += (texture2D(tex, clamp(v_coords + next * 1.485004, lo, hi)).rgb
          + texture2D(tex, clamp(v_coords - next * 1.485004, lo, hi)).rgb) * 0.1537497;
    sum += (texture2D(tex, clamp(v_coords + next * 3.465057, lo, hi)).rgb
          + texture2D(tex, clamp(v_coords - next * 3.465057, lo, hi)).rgb) * 0.1261313;
    sum += (texture2D(tex, clamp(v_coords + next * 5.445221, lo, hi)).rgb
          + texture2D(tex, clamp(v_coords - next * 5.445221, lo, hi)).rgb) * 0.0883153;
    sum += (texture2D(tex, clamp(v_coords + next * 7.425557, lo, hi)).rgb
          + texture2D(tex, clamp(v_coords - next * 7.425557, lo, hi)).rgb) * 0.0527774;
    sum += (texture2D(tex, clamp(v_coords + next * 9.406127, lo, hi)).rgb
          + texture2D(tex, clamp(v_coords - next * 9.406127, lo, hi)).rgb) * 0.0269186;
    sum += (texture2D(tex, clamp(v_coords + next * 11.386986, lo, hi)).rgb
          + texture2D(tex, clamp(v_coords - next * 11.386986, lo, hi)).rgb) * 0.0117176;
    gl_FragColor = vec4(sum, 1.0) * alpha;
}
