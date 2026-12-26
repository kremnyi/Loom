#ifndef LOOM_CHARTS_H
#define LOOM_CHARTS_H

#include "loom_bridge.h"

typedef struct { double x, y; } LoomChartPoint;
typedef struct { double width, height, scale, lower, upper, bottom, top; } LoomChartFrame;

LoomBridgeAnswer loom_charts_samples(const double *_Nonnull x, size_t count);
bool loom_charts_add(uint64_t samples, const double *_Nonnull values, size_t count);
uint32_t loom_charts_limits(uint64_t samples, uint32_t kind, size_t first, size_t end, bool dual_axis, const double *_Nonnull weights, size_t count, double *_Nonnull limits, size_t length);
LoomBridgeAnswer loom_charts_layout(void);
uint32_t loom_charts_stack(uint64_t layout, uint64_t samples, bool normalized, LoomChartFrame frame, const double *_Nonnull weights, size_t count, LoomChartPoint *_Nonnull points, size_t length);
uint32_t loom_charts_bands(uint64_t samples, size_t first, size_t end, size_t buckets, bool normalized, const double *_Nonnull weights, size_t count, double *_Nonnull bands, size_t length);
uint32_t loom_charts_spreads(size_t size, const double *_Nonnull values, size_t count, LoomChartPoint *_Nonnull spreads, size_t length);

#endif
