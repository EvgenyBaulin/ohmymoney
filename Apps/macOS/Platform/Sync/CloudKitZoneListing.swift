import AppCore
import CloudKit
import Foundation

/// Zone changes enumerate private records without requiring a queryable schema index.
enum CloudKitZoneListing {
  static func files(
    in zoneID: CKRecordZone.ID,
    addOperation: (CKFetchRecordZoneChangesOperation) -> Void
  ) throws -> [ExchangeFileInfo] {
    let configuration = CKFetchRecordZoneChangesOperation.ZoneConfiguration()
    configuration.previousServerChangeToken = nil
    configuration.desiredKeys = [CloudKitExchangeSchema.versionKey, CloudKitExchangeSchema.kindKey]
    let operation = CKFetchRecordZoneChangesOperation(
      recordZoneIDs: [zoneID], configurationsByRecordZoneID: [zoneID: configuration])
    // Each listing starts from scratch so a failed scan cannot leave a partial local cache.
    operation.fetchAllChanges = true
    let listing = Records(zoneID: zoneID)
    let reply = CloudKitReply<[ExchangeFileInfo]>()
    operation.recordWasChangedBlock = { id, result in listing.changed(id, result) }
    operation.recordWithIDWasDeletedBlock = { id, _ in listing.deleted(id) }
    operation.recordZoneFetchResultBlock = { _, result in
      if case .failure(let error) = result { listing.failed(error) }
    }
    operation.fetchRecordZoneChangesResultBlock = { result in
      reply.finish(
        Result {
          let files = try listing.files()
          try result.get()
          return files
        })
    }
    addOperation(operation)
    return try reply.get()
  }

  private final class Records: @unchecked Sendable {
    private let lock = NSLock()
    private let zoneID: CKRecordZone.ID
    private var records: [CKRecord.ID: ExchangeFileInfo] = [:]
    private var error: (any Error)?

    init(zoneID: CKRecordZone.ID) { self.zoneID = zoneID }

    func changed(_ id: CKRecord.ID, _ result: Result<CKRecord, any Error>) {
      lock.withLock {
        do {
          let record = try result.get()
          try CloudKitExchangeSchema.validate(record)
          guard id == record.recordID, id.zoneID == zoneID,
            let modified = record.modificationDate
          else { throw ExchangeTransportError.malformed }
          records[id] = ExchangeFileInfo(name: id.recordName, modified: modified)
        } catch {
          if self.error == nil { self.error = error }
        }
      }
    }

    func deleted(_ id: CKRecord.ID) {
      lock.withLock { _ = records.removeValue(forKey: id) }
    }

    func failed(_ error: any Error) {
      lock.withLock { if self.error == nil { self.error = error } }
    }

    func files() throws -> [ExchangeFileInfo] {
      try lock.withLock {
        if let error { throw error }
        return records.values.sorted { $0.name < $1.name }
      }
    }
  }
}
