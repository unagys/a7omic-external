#include "memory.h"
#include <windows.h>
#include <TlHelp32.h>
#include <Psapi.h>
#include <string>
#include <cstdint>
#include <memory>

namespace
{
	std::wstring to_wide_string(const std::string& value)
	{
		if (value.empty())
		{
			return {};
		}

		int required_size = MultiByteToWideChar(CP_UTF8, 0, value.c_str(), -1, nullptr, 0);

		if (required_size <= 0)
		{
			required_size = MultiByteToWideChar(CP_ACP, 0, value.c_str(), -1, nullptr, 0);

			if (required_size <= 0)
			{
				return {};
			}

			std::wstring converted(required_size, L'\0');
			MultiByteToWideChar(CP_ACP, 0, value.c_str(), -1, &converted[0], required_size);
			converted.pop_back();
			return converted;
		}

		std::wstring converted(required_size, L'\0');
		MultiByteToWideChar(CP_UTF8, 0, value.c_str(), -1, &converted[0], required_size);
		converted.pop_back();
		return converted;
	}
}

std::unique_ptr<memory_t> memory = std::make_unique<memory_t>();

std::uint32_t memory_t::find_process_id(const std::string& process_name)
{
	std::uint32_t local_process_id = 0;
	process_id = 0;
	process_match_count = 0;
	HANDLE snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, NULL);

	if (snapshot == INVALID_HANDLE_VALUE)
	{
		return local_process_id;
	}

	const std::wstring process_name_wide = to_wide_string(process_name);
	PROCESSENTRY32 process_entry{};
	process_entry.dwSize = sizeof(PROCESSENTRY32);

	if (Process32First(snapshot, &process_entry))
	{
		do
		{
			if (CompareStringOrdinal(process_name_wide.c_str(), -1, process_entry.szExeFile, -1, TRUE) == CSTR_EQUAL)
			{
				++process_match_count;
				local_process_id = process_entry.th32ProcessID;
			}
		} while (Process32Next(snapshot, &process_entry));
	}

	CloseHandle(snapshot);

	// Never attach to an arbitrary same-named process. The caller must make the
	// target unambiguous first.
	if (process_match_count != 1)
	{
		return 0;
	}

	process_id = local_process_id;
	return local_process_id;
}

std::uint64_t memory_t::find_module_address(const std::string& module_name)
{
	std::uint64_t module_address = 0;

	if (!process_handle)
	{
		return module_address;
	}

	DWORD process_id = GetProcessId(process_handle);
	HANDLE snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, process_id);

	if (snapshot == INVALID_HANDLE_VALUE)
	{
		return module_address;
	}

	const std::wstring module_name_wide = to_wide_string(module_name);
	MODULEENTRY32 module_entry{};
	module_entry.dwSize = sizeof(MODULEENTRY32);

	if (Module32First(snapshot, &module_entry))
	{
		do
		{
			if (CompareStringOrdinal(module_name_wide.c_str(), -1, module_entry.szModule, -1, TRUE) == CSTR_EQUAL)
			{
				module_address = reinterpret_cast<uint64_t>(module_entry.modBaseAddr);
				base_address = module_address;
				break;
			}
		} while (Module32Next(snapshot, &module_entry));
	}

	CloseHandle(snapshot);
	return module_address;
}

bool memory_t::attach_to_process(const std::string& process_name)
{
	const auto target_process_id = process_id != 0 ? process_id : find_process_id(process_name);
	if (target_process_id == 0)
	{
		return false;
	}

	HANDLE process = OpenProcess(
		PROCESS_QUERY_INFORMATION | PROCESS_VM_READ | PROCESS_VM_WRITE | PROCESS_VM_OPERATION,
		false,
		target_process_id);

	// OpenProcess returns NULL on failure, not INVALID_HANDLE_VALUE.
	if (process == nullptr || process == INVALID_HANDLE_VALUE)
	{
		return false;
	}

	process_handle = process;

	return true;
}

bool memory_t::IsConnected()
{
	return process_handle != nullptr && process_handle != INVALID_HANDLE_VALUE;
}

std::string memory_t::read_string(std::uint64_t address)
{
	std::int32_t string_length = read<std::int32_t>(address + 0x10);
	std::uint64_t string_address = (string_length >= 16) ? read<std::uint64_t>(address) : address;

	if (string_length == 0 || string_length > 255)
	{
		return "Unknown";
	}

	std::vector<char> buffer(string_length + 1, 0);
	Luck_ReadVirtualMemory(process_handle, reinterpret_cast<void*>(string_address), buffer.data(), buffer.size(), nullptr);

	return std::string(buffer.data(), string_length);
}

std::uint32_t memory_t::get_process_id()
{
	return process_id;
}

std::uint32_t memory_t::get_process_match_count()
{
	return process_match_count;
}

std::uint64_t memory_t::get_module_address()
{
	return base_address;
}

HANDLE memory_t::get_process_handle()
{
	return process_handle;
}
