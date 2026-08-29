#pragma once
#include <windows.h>
#include <TlHelp32.h>
#include <vector>
#include <string>
#include <memory>

extern "C" intptr_t
Luck_ReadVirtualMemory
(
	HANDLE ProcessHandle,
	PVOID BaseAddress,
	PVOID Buffer,
	SIZE_T NumberOfBytesToRead,
	PSIZE_T NumberOfBytesRead
);

extern "C" intptr_t
Luck_WriteVirtualMemory
(
	HANDLE Processhandle,
	PVOID BaseAddress,
	PVOID Buffer,
	SIZE_T NumberOfBytesToWrite,
	PSIZE_T NumberOfBytesWritten
);

class memory_t final
{
public:
	memory_t() = default;
	~memory_t() = default;

	std::uint32_t find_process_id(const std::string& process_name);
	std::uint64_t find_module_address(const std::string& module_name);

	bool attach_to_process(const std::string& process_name);

	std::string read_string(std::uint64_t address);
	bool IsConnected();

	template <typename T>
	T read(std::uint64_t address);

	template <typename T>
	bool read_checked(std::uint64_t address, T& value, std::intptr_t& status, SIZE_T& bytes_read);

	template <typename T>
	void write(std::uint64_t address, T value);

	std::uint32_t get_process_id();
	std::uint32_t get_process_match_count();
	std::uint64_t get_module_address();
	HANDLE get_process_handle();
private:
	std::uint32_t process_id = 0;
	std::uint32_t process_match_count = 0;
	std::uint64_t base_address = 0;
	HANDLE process_handle = nullptr;
};

template <typename T>
T memory_t::read(uint64_t address)
{
	T buffer{};

	Luck_ReadVirtualMemory(process_handle, reinterpret_cast<void*>(address), &buffer, sizeof(T), nullptr);

	return buffer;
}

template <typename T>
bool memory_t::read_checked(uint64_t address, T& value, std::intptr_t& status, SIZE_T& bytes_read)
{
	value = {};
	bytes_read = 0;
	status = Luck_ReadVirtualMemory(
		process_handle,
		reinterpret_cast<void*>(address),
		&value,
		sizeof(T),
		&bytes_read);

	// NTSTATUS is a signed 32-bit value. A direct syscall may leave the return
	// value zero-extended in RAX, so compare it as LONG rather than intptr_t.
	const auto nt_status = static_cast<LONG>(status);
	return nt_status >= 0 && bytes_read == sizeof(T);
}

template <typename T>
void memory_t::write(uint64_t address, T value)
{
	Luck_WriteVirtualMemory(process_handle, reinterpret_cast<void*>(address), &value, sizeof(T), nullptr);
}

extern std::unique_ptr<memory_t> memory;
