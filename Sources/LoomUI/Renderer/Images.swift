import CLoomHost
import Foundation
import LoomCore
@_spi(LoomDesktop) import LoomUI

public typealias HostPicture = LoomPageImage

extension LoomPageImage {
    public init(id: UInt32, scale: Double = 1.0, hosted: Bool = true, template: Bool = false) {
        self.init()
        borrowed = true
        self.id = id
        self.scale = scale
        is_hosted = hosted
        is_template = template
    }
}

public final class Images {
    public enum Art {
        case vector(LoomVector)
        case bitmap(UInt32, scale: Double)
    }

    private final class Note {
        fileprivate var isAwaited = false
        fileprivate var asked = false
        fileprivate var takesInk = false
        fileprivate var art: Art?
        fileprivate var picture: OwnedDerivedImage?
        fileprivate var frame: Int?
        fileprivate var isShown: Bool { if case let .bitmap(id, _)? = art { loom_host_page_shows_picture(id) } else { false } }

        fileprivate func install(_ source: ThemePicture) {
            picture = OwnedDerivedImage(source.pixels, width: UInt32(source.width))
            art = picture.map { .bitmap($0.id, scale: source.scale) }
        }
    }

    private var notes: [String: Note] = [:], leaving: Set<String> = []
    private var frame = 0, isPainting = false
    var symbols: [SystemSymbol.Look: CGSize?] = [:]
    private var registryObserver: NSObjectProtocol?
    private var owner: UInt64 { UInt64(UInt(bitPattern: ObjectIdentifier(self))) }
    typealias ThemePicture = (pixels: [UInt8], width: Int, scale: Double)

    enum NamedPicture { case vector(LoomVector), bitmap(ThemePicture) }

    private var iconSet: LoomIconCatalog?
    var inkPalette: Palette?
    private var themed: ((String) -> ThemePicture?)?
    private var named: ((String) -> NamedPicture?)?
    public var probe: (UInt32) -> (state: UInt32, size: CGSize) = { (loom_image_state($0), CGSize(width: Double(loom_image_width($0)), height: Double(loom_image_height($0)))) }
    private var session = loom_image_session()

    static let inkKey = "LoomRenderer.inkResources"
    private static var inkResources: Images? { Thread.current.threadDictionary[inkKey] as? Images }
    private static var pageOwner: Screen? { inkResources == nil ? Screen.rustResourceOwner : nil }
    static var request: UInt64 = 0
    static func requestImage(_ name: String, _ mode: String, _ width: Double, _ height: Double, _ scale: Double, _ current: UInt32, _ number: UInt64, media: Bool) -> LoomPageImage {
        if name.isEmpty {
            DesktopStage.release(number)
            return LoomPageImage()
        }
        request = number
        defer { request = 0 }
        let ink = inkResources
        let screen = ink == nil ? Screen.rustResourceOwner : nil
        guard let images = ink ?? screen?.images else { return LoomPageImage() }
        var image = images.pageImage(name, mode: mode, size: CGSize(width: width, height: height), scale: scale,
                                     current: Ink(rgba: current), painter: screen?.painter, flights: screen?.top.flights, media: media)
        if image.id == 0 { DesktopStage.sign(&image, as: number) }
        return image
    }

    public init() {
        _ = Environment.answersClusters
        loom_host_page_media_source({ host, generation, request in
            guard let text = Images.pageOwner?.rustHostText(String(cString: host)), text.generation == generation else { return }
            let items = text.emoji.filter { !$0.id.isEmpty && !$0.id.contains("\n") }
            let visible = CGRect(x: request.x, y: request.y, width: request.width, height: request.height)
            let tiles = text.tiles?(visible, request.scale, Ink(request.r, request.g, request.b, request.a)) ?? []
            var places = tiles.map { LoomPageTextImage(x: $0.frame.minX, y: $0.frame.minY, width: $0.frame.width, height: $0.frame.height, handle: $0.picture.id, in_line: false, covered: false) }
            places += items.map { LoomPageTextImage(x: $0.rect.minX, y: $0.rect.minY, width: $0.rect.width, height: $0.rect.height, handle: 0, in_line: true, covered: $0.spoiler) }
            withExtendedLifetime(tiles) {
                loom_host_page_text_images_set(text.size.width, text.size.height, text.emojiInk?.packed ?? 0,
                                               items.map(\.id).joined(separator: "\n"), places, places.count)
            }
        }, { name in
            let name = String(cString: name)
            guard let screen = Images.pageOwner, screen.images.host == nil || screen.images.hostUsesDeclaredNames else { return LoomRegisteredAsset() }
            guard let source = screen.painter.mediaPlayers.source(name), let id = source.dataID, !screen.images.hostHandles(name) else { return LoomRegisteredAsset(version: .max, handle: 0) }
            var request = LoomLottieRequest(owner: screen.images.owner, revision: UInt64(source.payload?.revision ?? 0), length: 0, action: UInt32(LoomLottieFind), upload: false, removed: false)
            let image = loom_image_load_lottie(&request, id, id.utf8.count, nil, 0)
            return LoomRegisteredAsset(version: request.revision + 1, handle: image.id)
        }, { old, new in
            Images.pageOwner?.images.sameContent(String(cString: old), String(cString: new)).map { $0 ? 2 : 1 } ?? 0
        }, { owner, tint, index, count, name, x, y, width, height, hidden in
            guard let screen = Images.pageOwner, screen.hostedPage != nil, screen.hostingView?.images != nil, screen.document.uses(.spans),
                  let element = screen.runtime.projectedElement(instance: owner), element.kind == .text, !element.style.spans.isNull else { return }
            if index == 0 { screen.emojiItems.removeAll(keepingCapacity: true) }
            screen.emojiItems.append((CGRect(x: x, y: y, width: width, height: height), String(cString: name), hidden))
            guard index + 1 == count, let pictures = screen.painter.mountEmoji?(screen.emojiItems, element, .zero, Ink(rgba: tint)) else { return }
            for (i, picture) in pictures.enumerated() {
                if let p = picture { loom_host_page_inline_reply(UInt32(i), p.id, p.frame.minX, p.frame.minY, p.frame.width, p.frame.height) }
            }
        }, {
            Images.requestImage(String(cString: $0), String(cString: $1), $2, $3, $4, $5, $6, media: true)
        }, { Images.pageOwner?.requestModel(String(cString: $0), $1) })
        loom_host_page_image_source { Images.requestImage(String(cString: $0), String(cString: $1), $2, $3, $4, $5, $6, media: false) }
    }

    deinit {
        if let registryObserver { NotificationCenter.default.removeObserver(registryObserver) }
        if registryObserver != nil {
            var request = LoomLottieRequest(owner: owner, revision: 0, length: 0, action: UInt32(LoomLottieClear), upload: false, removed: false)
            _ = loom_image_load_lottie(&request, "", 0, nil, 0)
        }
        for (name, note) in notes where note.asked { asking(name, false) }
    }

    func registeredPicture(_ source: LoomMediaSource) -> (image: LoomLottieImage, revision: Int)? {
        guard source.kind == "lottie", let id = source.dataID else { return nil }
        if registryObserver == nil {
            registryObserver = NotificationCenter.default.addObserver(forName: LoomMediaData.didChange, object: nil, queue: nil) { [weak self] notification in
                guard let self, let key = notification.userInfo?[LoomMediaData.changedIDKey] as? String else { return }
                var request = LoomLottieRequest(owner: self.owner, revision: 0, length: 0, action: UInt32(LoomLottieForget), upload: false, removed: false)
                _ = loom_image_load_lottie(&request, key, key.utf8.count, nil, 0)
                guard request.removed else { return }
                loom_host_page_registered_image_changed()
                RenderWindows.current.redraw(64)
            }
        }
        let payload = source.payload
        var request = LoomLottieRequest(owner: owner, revision: UInt64(payload?.revision ?? 0), length: payload?.data.count ?? 0, action: UInt32(LoomLottieUse), upload: false, removed: false)
        var image = loom_image_load_lottie(&request, id, id.utf8.count, nil, 0)
        if request.upload, let payload { image = loom_image_load_lottie(&request, id, id.utf8.count, Array(payload.data), payload.data.count) }
        return image.id == 0 ? nil : (image, Int(request.revision))
    }

    public func art(_ name: String) -> Art? { hostHandles(name) ? nil : themeArt(name) }

    func themeArt(_ name: String) -> Art? {
        if let note = notes[name] {
            if note.frame == nil { return note.art }
            if leaving.contains(name), isWatched(name) { drop(name) }
            else {
                note.frame = frame
                return note.art
            }
        }
        if name.hasPrefix(LoomFlights.ghostPrefix) { return nil }
        let note = Note()
        note.frame = frame
        notes[name] = note
        if !name.isEmpty, let themed {
            note.asked = true
            asking(name, true)
            let picture = themed(name)
            guard notes[name] === note else { return nil }
            if let picture { note.install(picture) }
        }
        let isWatched = isWatched(name)
        note.isAwaited = isWatched && note.art == nil
        if note.art == nil, !isWatched {
            if let vector = iconSet?.vector(named: name) {
                note.art = .vector(vector)
                note.takesInk = true
            } else if let named, !name.utf8.contains(UInt8(ascii: ":")), LoomRuntimeLimits.isPlainImageName(name) {
                if !note.asked { asking(name, true) }
                note.asked = true
                if !hasSystemSymbol(name), let source = named(name) {
                    guard notes[name] === note else { return nil }
                    switch source {
                    case let .vector(vector): note.art = .vector(vector)
                    case let .bitmap(picture): note.install(picture)
                    }
                    note.takesInk = note.art != nil
                }
            }
            if note.art == nil { Log.missing("image", name) }
        }
        if !isWatched, !leaving.contains(name) { note.frame = nil }
        return note.art
    }

    public func holds(_ name: String) -> Bool {
        hostHandles(name) || themeArt(name) != nil
    }

    public func awaits(_ name: String) -> Bool { notes[name]?.isAwaited == true }

    func beginFrame() {
        let current = loom_image_session()
        if session != current {
            session = current
            symbols = [:]
            wear(icons: iconSet, pictures: themed, named: named)
        }
        for name in leaving where !mayShow(name) || isWatched(name) { drop(name) }
        frame &+= 1
        isPainting = true
    }

    func endFrame() { isPainting = false }

    func invalidate(_ names: Set<String>) -> Bool {
        let isShown = names.contains { mayShow($0) && isWatched($0) }
        forget(names)
        return isShown
    }

    func forget(_ names: Set<String>) {
        if !names.isEmpty { loom_host_page_registered_image_changed() }
        for name in names {
            guard mayShow(name) else { drop(name); continue }
            leaving.insert(name)
            if let note = notes[name], note.frame == nil { note.frame = frame }
        }
        letGoUnlessDrawn()
    }

    func letGoUnlessDrawn() {
        guard !isDrawn() else { return }
        leaving.forEach(drop)
    }

    private func mayShow(_ name: String) -> Bool {
        guard let note = notes[name] else { return false }
        if case .bitmap? = note.art, isLed() { return note.frame == nil || isPainting || Images.request != 0 || note.isShown }
        return note.frame == nil || isPainting || note.frame == frame || note.isShown
    }

    private func drop(_ name: String) {
        leaving.remove(name)
        if notes.removeValue(forKey: name)?.asked == true { asking(name, false) }
    }

    func takesInk(_ name: String) -> Bool {
        !hostHandles(name) && notes[name]?.takesInk == true
    }

    func wear(icons: LoomIconCatalog?, pictures: ((String) -> ThemePicture?)?, named: ((String) -> NamedPicture?)? = nil) {
        for (name, note) in notes where note.asked { asking(name, false) }
        loom_host_page_registered_image_changed()
        (iconSet, themed, self.named, notes, leaving) = (icons, pictures, named, [:], [])
    }

    static func isSymbol(_ name: String) -> Bool { !name.isEmpty && name.utf8.allSatisfy { 97...122 ~= $0 || 48...57 ~= $0 || $0 == 46 } }

    var hostUsesDeclaredNames = false
    public var host: ((String, CGSize) -> HostPicture?)? { didSet { hostUsesDeclaredNames = false; loom_host_page_registered_image_changed() } }
    private(set) var hostMode = "fill"
    var asksHost: (String) -> Bool = { _ in false }
    private var asked: (name: String, handles: Bool, frame: Int)?
    var sameContent: (_ one: String, _ other: String) -> Bool? = { _, _ in nil }
    var hostLoads: (_ name: String, _ size: CGSize, _ mode: String) -> HostPicture? = { _, _, _ in nil }
    var isWatched: (String) -> Bool = { _ in false }
    var isDrawn: () -> Bool = { true }
    var isLed: () -> Bool = { false }
    var asking: (_ name: String, _ isAsking: Bool) -> Void = { _, _ in }
    var hostSize: ((String) -> CGSize?)?

    func hostHandles(_ name: String) -> Bool {
        if !isPainting || asked?.frame != frame || asked?.name != name { asked = (name, asksHost(name), frame) }
        return asked?.handles == true
    }

    func hosted(_ name: String, _ size: CGSize, mode: String) -> HostPicture? {
        hostMode = mode.isEmpty ? "fill" : mode
        defer { hostMode = "fill" }
        return host?(name, size)
    }

    func pageImage(_ name: String, mode: String, size: CGSize, scale: Double, current: Ink, painter: Painter? = nil, flights: Flights? = nil, media: Bool = false) -> LoomPageImage {
        if name == "\u{1f}wallpaper" {
            if let painter { return painter.themeWallpaperPicture().map { HostPicture(id: $0, hosted: false) } ?? LoomPageImage() }
            if let note = notes[name] { return note.picture.map { HostPicture(id: $0.id, hosted: false) } ?? LoomPageImage() }
            guard case let .pattern(image, _, _, _, _)? = inkPalette?.wallpaper().mode else { return LoomPageImage() }
            let note = Note()
            note.picture = OwnedDerivedImage(image.packedPixels, width: UInt32(image.width))
            notes[name] = note
            return note.picture.map { HostPicture(id: $0.id, hosted: false) } ?? LoomPageImage()
        }
        let mask = mode == "\u{1f}mask"
        if !mask, let picture = painter?.swipes.picture(named: name).map({ HostPicture(id: $0) }) ?? flights?.picture(named: name) { return picture }
        if !mask, let image = hosted(name, size, mode: mode) {
            return hostUsesDeclaredNames && image.id != 0 ? loom_page_registered(image) : image
        }
        if !mask, let source = painter.map({ $0.mediaPlayers.source(name) }) ?? LoomMediaSource(name) {
            if source.isData, source.kind == "lottie" {
                return loom_page_registered(registeredPicture(source).map { HostPicture(id: $0.image.id) } ?? loom_page_image_miss(source.payload == nil ? LoomPicturePending : LoomPictureFailed))
            }
        }
        switch media ? nil : (mask ? themeArt(name) : art(name)) {
        case let .bitmap(id, scale)?:
            guard probe(id).state != 0 else { return loom_page_image_miss(LoomPicturePending) }
            let image = HostPicture(id: id, scale: scale, hosted: false, template: takesInk(name))
            return isWatched(name) ? image : loom_page_registered(image)
        case let .vector(vector)?:
            let bytes = vector.encoded()
            let request = LoomVectorRequest(width: size.width, height: size.height, scale: scale, zoom: 1, side: 0, inset: 0, tint: .max, current: current.packed,
                                            color: 0, corner: 0, flip: false, mirror: false)
            return loom_page_vector(bytes, bytes.count, request, takesInk(name))
        case nil:
            var image = LoomPageImage()
            if mask || (!media && awaits(name)) {
                return loom_page_image_miss(awaits(name) && mode != "\u{1f}effect" ? LoomPicturePending : LoomPictureAbsent)
            }
            switch painter?.stand(name) ?? .empty {
            case .empty:
                guard !media, hostHandles(name) else { return loom_page_image_miss(LoomPictureAbsent) }
                guard var waiting = hostLoads(name, size, mode) else { return loom_page_registered(loom_page_image_miss(LoomPictureFailed)) }
                if waiting.id != 0 { waiting.miss = UInt8(LoomPictureReserved.rawValue) }
                return loom_page_registered(waiting)
            case .track: image.fallback_tint = painter?.placeholderTrack.packed ?? 0
            case let .person(start, end): (image.fallback_tint, image.fallback_end) = (start.packed, end.packed)
            }
            (image.width, image.height, image.has_tint) = (size.width, size.height, true)
            return !media && hostUsesDeclaredNames && hostHandles(name) ? loom_page_registered(image) : image
        }
    }

    func size(_ name: String) -> CGSize? {
        if hostHandles(name) { return hostSize?(name) }
        switch art(name) {
        case let .vector(vector)?: return vector.size
        case let .bitmap(id, scale)?:
            let bitmap = probe(id)
            guard bitmap.state == 1 else { return nil }
            return CGSize(width: bitmap.size.width / scale, height: bitmap.size.height / scale)
        case nil: return nil
        }
    }

    func loading(_ name: String) -> Bool {
        guard case let .bitmap(id, _)? = art(name) else { return false }
        return probe(id).state == 0
    }
}
