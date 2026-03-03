import {
    AfterViewInit,
    Component,
    ElementRef,
    Input,
    OnChanges,
    OnDestroy,
    SimpleChanges,
    ViewChild
} from '@angular/core'
import { Terminal } from '@xterm/xterm'
import { FitAddon } from '@xterm/addon-fit'
import { TerminalMeta } from './state'

const TERMINAL_UNAVAILABLE_PREFIX = '[terminal unavailable]'
const TERMINAL_API_MISSING_MESSAGE = 'Electron preload API is unavailable. Run inside Electron (not plain browser).'

type VimaiApi = Window['vimai']

function getVimaiApi(): VimaiApi | null {
    return Object.prototype.hasOwnProperty.call(window, 'vimai') ? window.vimai : null
}

@Component({
    selector: 'app-terminal-tab',
    standalone: true,
    template: '<div #surface class="terminal-surface" [style.display]="visible ? \'block\' : \'none\'"></div>'
})
export class TerminalTabComponent implements AfterViewInit, OnChanges, OnDestroy {
    @Input({ required: true }) tab!: TerminalMeta
    @Input() visible = false
    @Input() cwd?: string

    @ViewChild('surface', { static: true }) surfaceRef!: ElementRef<HTMLDivElement>

    private term: Terminal | null = null
    private fitAddon: FitAddon | null = null
    private cleanupData: (() => void) | null = null
    private cleanupExit: (() => void) | null = null
    private resizeObserver: ResizeObserver | null = null
    private isBooted = false

    ngAfterViewInit(): void {
        this.bootTerminal()
    }

    ngOnChanges(changes: SimpleChanges): void {
        if (!this.isBooted || !this.term) {
            return
        }

        if (changes['visible'] && this.visible) {
            this.fitAndResize()
        }
    }

    ngOnDestroy(): void {
        this.resizeObserver?.disconnect()
        this.cleanupData?.()
        this.cleanupExit?.()
        this.term?.dispose()
        this.term = null
        this.fitAddon = null
    }

    private bootTerminal() {
        if (this.isBooted) {
            return
        }

        const term = new Terminal({
            cursorBlink: true,
            theme: {
                background: '#11151b'
            },
            fontSize: 13
        })

        const fit = new FitAddon()
        term.loadAddon(fit)
        term.open(this.surfaceRef.nativeElement)

        this.term = term
        this.fitAddon = fit
        this.isBooted = true

        this.fitAndResize()

        const api = getVimaiApi()
        if (!api) {
            term.writeln(`\r\n${TERMINAL_UNAVAILABLE_PREFIX} ${TERMINAL_API_MISSING_MESSAGE}`)
            return
        }

        void api
            .createTerminal({ id: this.tab.id, cwd: this.cwd, command: this.tab.defaultCommand })
            .catch((error: unknown) => {
                const message = error instanceof Error ? error.message : String(error)
                term.writeln(`\r\n${TERMINAL_UNAVAILABLE_PREFIX} ${message}`)
            })

        this.cleanupData = api.onTerminalData((event) => {
            if (event.id === this.tab.id) {
                term.write(event.data)
            }
        })

        this.cleanupExit = api.onTerminalExit((event) => {
            if (event.id === this.tab.id) {
                term.writeln(`\r\n[process exited with code ${event.exitCode}]`)
            }
        })

        term.onData((data) => {
            void api.writeTerminal({ id: this.tab.id, data })
        })

        this.resizeObserver = new ResizeObserver(() => {
            this.fitAndResize()
        })
        this.resizeObserver.observe(this.surfaceRef.nativeElement)
    }

    private fitAndResize() {
        if (!this.term || !this.fitAddon) {
            return
        }

        const api = getVimaiApi()
        if (!api) {
            return
        }

        this.fitAddon.fit()
        void api.resizeTerminal({ id: this.tab.id, cols: this.term.cols, rows: this.term.rows })
    }
}
