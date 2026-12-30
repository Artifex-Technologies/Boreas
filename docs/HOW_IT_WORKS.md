# How Boreas answers

The code is in `core/`, a library without a window. It never asks the internet itself: whoever uses it brings the texts that the
addresses in `space.rs` and `clouds.rs` answer with.

## Dark

The sky counts as dark while the sun is at least 12 degrees below the horizon. "Tonight" is the dark time that is now or begins in the next
24 hours. In a polar summer there is none, and the answer is no, whatever Kp is. (`sky.rs`: the short formulas for sun and moon, good to
about 0.1 and 1 degree.)

When the moon is up and more than half lit during the hours of the answer, that is said too: it drowns fainter lights.

## Clear

Open-Meteo gives low, middle, and high clouds for each hour. High clouds count half, because the lights shine through thin ones. Up to 30 %
covered is clear, up to 70 % has gaps.

It is asked for two points: the place, and 100 km farther toward the lights. When the lights stand low, the view to them passes through the
clouds there: at 5 degrees above the horizon it meets high clouds about 110 km away. For lights overhead only the first point counts.

## Near

The lights lie in a ring around the magnetic pole. What counts is the **corrected magnetic latitude**: Boreas follows the line of the
Earth's magnetic field (IGRF-14) from 100 km above the place out to the magnet's equator. For twelve stations of the Tromsø Geophysical
Observatory the result is within 0.35 degrees of what NASA works out (`magnet.rs`, `as_nasa_has_it`).

- **The next hour:** NOAA's OVATION map. The nearest spot with a value of 10 or more says how high the lights stand.
- **Later hours:** the forecast of Kp. At Kp 0 the ring's outer edge is at 66 degrees, and each step brings it 2 degrees closer to the
  equator. That is NOAA's own rule of thumb.

The lights are taken to be 200 km high and visible from up to 1000 km away. From 50 degrees above the horizon they count as overhead, and
below 20 as low.

## Known limitations

- Kp is one number for the whole planet and three hours. The lights often come in bursts of minutes.
- The ring's inner edge, used far north of it only, is an estimate (75 degrees).
- City lights, mountains, and the color of the sky in the first hour of darkness are not taken into account.
