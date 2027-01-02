import CLoomHost
import Foundation

enum Dust {
    static let frame = 1.0 / 30
    private static let most = 6000.0
    private static let speck = 10.0 / 9

    struct Patch {
        let rect: CGRect
        let bounds: CGRect
        let births: Double
        let seed: Int
        var from = -Double.infinity
        var until = Double.infinity

        func specks(at time: Double, _ draw: (CGRect, Double) -> Void) {
            var values = [Double](repeating: 0, count: 3 * Int(min(Dust.most + 1, max(1, births.rounded(.up)))))
            let count = loom_word_specks(time, rect.minX, rect.minY, rect.width, rect.height, births, UInt64(seed), from, until, &values, values.count)
            for i in stride(from: 0, to: count, by: 3) {
                let dot = CGRect(x: values[i], y: values[i + 1], width: Dust.speck, height: Dust.speck)
                if bounds.contains(dot) { draw(dot, values[i + 2]) }
            }
        }
    }
}
