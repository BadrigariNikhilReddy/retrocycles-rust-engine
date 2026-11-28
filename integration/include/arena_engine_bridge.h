#ifndef ARMAGETRON_ARENA_ENGINE_BRIDGE_H
#define ARMAGETRON_ARENA_ENGINE_BRIDGE_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct ArenaCoord {
    float x;
    float y;
} ArenaCoord;

/* Returns 1 and writes output on a hit. Returns 0 and leaves output unchanged
 * on a miss or when output is null. */
uint32_t arena_checked_half_edge_intersection(
    ArenaCoord start,
    ArenaCoord end,
    ArenaCoord other_start,
    ArenaCoord other_end,
    ArenaCoord *output);

/* Writes the infinite-line intersection or original near-parallel fallback.
 * A null output pointer is ignored. */
void arena_unchecked_half_edge_intersection(
    ArenaCoord start,
    ArenaCoord end,
    ArenaCoord other_start,
    ArenaCoord other_end,
    ArenaCoord *output);

#ifdef __cplusplus
}
#endif

#endif
