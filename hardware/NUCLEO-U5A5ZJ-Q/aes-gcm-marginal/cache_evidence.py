"""Shared interpretation of the versioned ICACHE evidence extension."""

import struct

EXTENSION = struct.Struct("<16I")
PREFETCH = 1 << 8  # RM0456 Rev. 7 §7.9.1 FLASH_ACR.PRFTEN


def cache_fields(data, before, after):
    if any(c["icache_cr"] != 5 or c["flash_acr"] & PREFETCH
           for c in (before, after)):
        raise ValueError("unexpected ICACHE or Flash prefetch configuration")
    values = EXTENSION.unpack(data)
    result = {"cache_configuration": "icache_two_way", "icache_ways": 2}
    names = ("cr", "sr", "ier", "crr0", "crr1", "crr2", "crr3")
    for label, words in (("before", values[:7]), ("after", values[7:14])):
        if (words[0] != 0x30005 or words[1] & ~2
                or words[2:] != (0, 0x200, 0x200, 0x200, 0x200)):
            raise ValueError(f"invalid ICACHE matrix configuration ({label})")
        result.update({f"icache_matrix_{label}_{name}": value
                       for name, value in zip(names, words)})
    hits, misses = values[14:]
    if misses > 0xffff:
        raise ValueError("invalid ICACHE miss counter width")
    saturated = hits == 0xffffffff or misses == 0xffff
    return {
        **result, "matrix_cache_hits": hits, "matrix_cache_misses": misses,
        "matrix_cache_counter_status": "saturated" if saturated else
        "empty" if not hits + misses else "complete",
        "matrix_cache_hit_ratio": hits / (hits + misses)
        if not saturated and hits + misses else None,
    }
