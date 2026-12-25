#if LOOM_PORTABLE
import LoomCore
import XCTest

final class Mutant00RowMotionStageTests: RowMotionStageTests {
    override func setUp() {
        super.setUp()
        loomMutant = 0
    }

    override func tearDown() {
        super.tearDown()
        loomMutant = 0
    }
}

final class Mutant31RowMotionStageTests: RowMotionStageTests {
    override func setUp() {
        super.setUp()
        loomMutant = 31
    }

    override func tearDown() {
        super.tearDown()
        loomMutant = 0
    }
}

final class Mutant32RowMotionStageTests: RowMotionStageTests {
    override func setUp() {
        super.setUp()
        loomMutant = 32
    }

    override func tearDown() {
        super.tearDown()
        loomMutant = 0
    }
}

final class Mutant33RowMotionStageTests: RowMotionStageTests {
    override func setUp() {
        super.setUp()
        loomMutant = 33
    }

    override func tearDown() {
        super.tearDown()
        loomMutant = 0
    }
}

final class Mutant34RowMotionStageTests: RowMotionStageTests {
    override func setUp() {
        super.setUp()
        loomMutant = 34
    }

    override func tearDown() {
        super.tearDown()
        loomMutant = 0
    }
}

final class Mutant00DesktopStageTests: DesktopStageTests {
    override func setUp() {
        super.setUp()
        loomMutant = 0
    }

    override func tearDown() {
        super.tearDown()
        loomMutant = 0
    }
}

final class Mutant35DesktopStageTests: DesktopStageTests {
    override func setUp() {
        super.setUp()
        loomMutant = 35
    }

    override func tearDown() {
        super.tearDown()
        loomMutant = 0
    }
}

final class Mutant36DesktopStageTests: DesktopStageTests {
    override func setUp() {
        super.setUp()
        loomMutant = 36
    }

    override func tearDown() {
        super.tearDown()
        loomMutant = 0
    }
}
#endif
