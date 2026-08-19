export interface PackageManager {
	install(pkg: string): Promise<void>;
	uninstall(pkg: string): Promise<void>;
	list(): Promise<string[]>;
}
